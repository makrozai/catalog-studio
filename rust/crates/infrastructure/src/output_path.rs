//! Plans and writes the dated output folder `<root>\<fecha>\<país>\<modo>`
//! (specs S2/S4 of `odd/tasks/output-path.md`): conflict resolution with the
//! `_N` suffix and atomic runs through [`RunDirectory`] staging.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::path_component::is_single_normal_component;
use crate::run_dir::RunDirectory;
use crate::xml_write::write_bundle;

/// How to resolve a run that already has output for its key (spec S4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputStrategy {
    /// Rewrite `<fecha>\<país>\<modo>` in place, keeping the unsuffixed date.
    Replace,
    /// Use the first date folder (`fecha`, `fecha_1`, `fecha_2`…) whose
    /// `<país>\<modo>` is free for this key.
    New,
}

/// The destination a run was planned for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputPlan {
    /// `<root>\<fecha>\<país>\<modo>` — the folder the run is written into.
    pub dir: PathBuf,
    /// `<root>\<fecha>` — the folder that carries the `_N` suffixes.
    pub date_dir: PathBuf,
    /// The country component (`NI`/`HN`) already joined into `dir`.
    pub country: String,
}

/// Every way planning or writing can fail. The UI renders `Display`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputError {
    /// No output root configured, missing on disk, or not a directory.
    RootMissing,
    /// A date/country/mode component is not a single normal path component.
    InvalidComponent,
    /// Local filesystem failure.
    Io(String),
}

impl fmt::Display for OutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OutputError::RootMissing => write!(
                f,
                "no hay una carpeta de salida configurada o la ruta ya no existe"
            ),
            OutputError::InvalidComponent => {
                write!(f, "nombre de carpeta inválido en la ruta de salida")
            }
            OutputError::Io(message) => write!(f, "{message}"),
        }
    }
}

/// `true` when `<root>\<fecha>\<país>\<modo>` already exists, so the caller
/// knows it has to ask before overwriting. Applies the same component
/// validation as [`plan`]: an invalid `fecha`/`país`/`modo` is never probed
/// (it would reach outside `root`) and answers `false`.
pub fn exists(root: &Path, date: &str, country: &str, mode: &str) -> bool {
    if !is_single_normal_component(date)
        || !is_single_normal_component(country)
        || !is_single_normal_component(mode)
    {
        return false;
    }
    root.join(date).join(country).join(mode).is_dir()
}

/// Resolves the destination folder for (date, country, mode) applying
/// `strategy`. Pure path math: nothing is created here — `write_run`
/// creates `<root>\<fecha>\<país>` when the run is actually written.
/// `New` walks `fecha`, `fecha_1`, `fecha_2`… and stops at the first
/// folder whose `<país>\<modo>` is free for this key.
pub fn plan(
    root: &Path,
    date: &str,
    country: &str,
    mode: &str,
    strategy: OutputStrategy,
) -> Result<OutputPlan, OutputError> {
    if root.as_os_str().is_empty() || !root.is_dir() {
        return Err(OutputError::RootMissing);
    }
    if !is_single_normal_component(date)
        || !is_single_normal_component(country)
        || !is_single_normal_component(mode)
    {
        return Err(OutputError::InvalidComponent);
    }

    let date_dir = match strategy {
        OutputStrategy::Replace => root.join(date),
        OutputStrategy::New => {
            let mut candidate = root.join(date);
            let mut suffix = 1_u32;
            while candidate.join(country).join(mode).exists() {
                candidate = root.join(format!("{date}_{suffix}"));
                suffix += 1;
            }
            candidate
        }
    };

    let dir = date_dir.join(country).join(mode);
    Ok(OutputPlan {
        dir,
        date_dir,
        country: country.to_string(),
    })
}

/// An existing run folder parked aside with a rename while its replacement
/// is written (D1): [`ReplaceStash::take`] moves `<fecha>\<país>\<modo>` to
/// a hidden sibling `.{modo}-{pid}-{epoch}.stash` inside the same parent
/// (same filesystem, so the rename is atomic; `epoch` is the park time in
/// unix seconds), and the caller must then either
/// [`ReplaceStash::discard`] it once the new run committed or
/// [`ReplaceStash::restore`] it when the write failed. A stash left
/// behind by a crash is swept by [`ReplaceStash::take`] once its park
/// epoch is past [`STALE_STASH_GRACE`].
pub struct ReplaceStash {
    original: PathBuf,
    parked: PathBuf,
}

/// Grace period before a parked stash is considered orphaned (FIX SOON):
/// `.{modo}-{pid}-{epoch}.stash` can only be discarded by the pid that
/// parked it, so a crash between [`ReplaceStash::take`] and `discard`
/// would leave the folder in the user's dated output dir forever. The
/// epoch is the **park time**, so a stash younger than this may still
/// belong to a concurrent app instance mid-write and is never touched.
/// The content's mtime cannot decide that: `rename` preserves the
/// parked run's mtime, which is commonly days old, and would make a
/// freshly parked stash look stale at once.
const STALE_STASH_GRACE: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// Unix seconds at call time — the park time [`ReplaceStash::take`]
/// stamps into a stash's name. Unlike the folder's mtime it records when
/// the park happened (`rename` preserves the mtime of the run parked).
fn park_epoch() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default()
}

/// The park time stamped into `name` by [`ReplaceStash::take`]
/// (`.{mode}-{pid}-{epoch}.stash`), or `None` when the name carries no
/// readable epoch (nothing sweeps such a name: only a known park time
/// may be judged against the grace).
fn stash_parked_epoch(name: &str, prefix: &str) -> Option<u64> {
    let rest = name.strip_prefix(prefix)?.strip_suffix(".stash")?;
    let (pid, epoch) = rest.rsplit_once('-')?;
    pid.parse::<u32>().ok()?;
    epoch.parse().ok()
}

/// Removes orphaned `.{modo}-*.stash` folders in `parent` — the same
/// `<fecha>\<país>` scope as the key — whose **park epoch** is older than
/// [`STALE_STASH_GRACE`]. The content's mtime is not consulted: `rename`
/// preserves the parked run's mtime, so a stash parked from an old run
/// would read as stale the instant it exists. Best effort: a stash that
/// cannot be aged or removed is left for a later sweep and never fails
/// the write.
fn sweep_stale_stashes(parent: &Path, mode: &str) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    let prefix = format!(".{mode}-");
    let now = park_epoch();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !name.starts_with(&prefix) || !name.ends_with(".stash") {
            continue;
        }
        let Some(parked_at) = stash_parked_epoch(name, &prefix) else {
            continue;
        };
        // A park time in the future (clock skew) reads as "fresh".
        if now.saturating_sub(parked_at) <= STALE_STASH_GRACE.as_secs() {
            continue;
        }
        let _ = remove_any(&entry.path());
    }
}

impl ReplaceStash {
    /// Renames `dir` aside when it exists — `Ok(None)` when it does not —
    /// first sweeping this key's stashes whose park epoch is past
    /// [`STALE_STASH_GRACE`] and then clearing a same-pid leftover from a
    /// failed discard of this very process.
    pub fn take(dir: &Path) -> Result<Option<ReplaceStash>, OutputError> {
        let name = dir.file_name().and_then(|name| name.to_str());
        let parent = dir.parent();
        // Sweep before the existence check: the crash this guards against
        // already renamed `dir` away, so `dir` may no longer exist while
        // its orphaned stash does.
        if let (Some(name), Some(parent)) = (name, parent) {
            sweep_stale_stashes(parent, name);
        }
        if !dir.exists() {
            return Ok(None);
        }
        let (Some(name), Some(parent)) = (name, parent) else {
            return Err(OutputError::InvalidComponent);
        };
        let parked = parent.join(format!(
            ".{name}-{}-{}.stash",
            std::process::id(),
            park_epoch()
        ));
        if parked.exists() {
            remove_any(&parked)?;
        }
        std::fs::rename(dir, &parked).map_err(|err| OutputError::Io(err.to_string()))?;
        Ok(Some(ReplaceStash {
            original: dir.to_path_buf(),
            parked,
        }))
    }

    /// Deletes the parked folder: the replacement already committed.
    pub fn discard(self) -> Result<(), OutputError> {
        remove_any(&self.parked)
    }

    /// Puts the parked folder back at its original path.
    pub fn restore(self) -> Result<(), OutputError> {
        std::fs::rename(&self.parked, &self.original)
            .map_err(|err| OutputError::Io(err.to_string()))
    }
}

/// Removes a directory tree or a stray file alike (the parked path mirrors
/// whatever was at the target folder's location).
fn remove_any(path: &Path) -> Result<(), OutputError> {
    let removed = if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    removed.map_err(|err| OutputError::Io(err.to_string()))
}

/// Writes the complete run into `plan.dir` atomically through [`RunDirectory`]
/// staging: an existing `plan.dir` is parked aside with [`ReplaceStash`] and
/// only deleted once the new run committed, so a failed write leaves the
/// previous run byte-identical at its original path (D1). `Replace` rewrites
/// and `New` writes into a folder that was free at planning time. A discard
/// that fails after the commit never fails the run: the landed run reports
/// success and its parked copy stays for [`ReplaceStash::take`]'s sweep.
pub fn write_run(plan: &OutputPlan, files: &[(String, String)]) -> Result<PathBuf, OutputError> {
    write_run_with(plan, files, ReplaceStash::discard)
}

/// [`write_run`] with the post-commit discard step injected, so a test can
/// force the failure a landed run must tolerate. The filesystem cannot be
/// forced to fail it after the park: a read-only child is cleared by
/// `remove_dir_all` and an open handle blocks the park's rename instead.
fn write_run_with(
    plan: &OutputPlan,
    files: &[(String, String)],
    discard: impl FnOnce(ReplaceStash) -> Result<(), OutputError>,
) -> Result<PathBuf, OutputError> {
    let stash = ReplaceStash::take(&plan.dir)?;
    match write_staged_run(plan, files) {
        Ok(path) => {
            if let Some(stash) = stash {
                // The run committed: a failed discard only leaves the
                // parked copy behind, and the next `take` for this key
                // sweeps it once STALE_STASH_GRACE expires — a landed run
                // must not be reported as a write failure.
                let _ = discard(stash);
            }
            Ok(path)
        }
        Err(error) => Err(match stash {
            None => error,
            Some(stash) => match stash.restore() {
                Ok(()) => error,
                Err(restore) => OutputError::Io(format!(
                    "{error}; no se pudo restaurar la corrida anterior: {restore}"
                )),
            },
        }),
    }
}

/// Stages the run beside its target and renames it into place; the caller
/// owns the [`ReplaceStash`] for the `plan.dir` that occupied the slot.
fn write_staged_run(plan: &OutputPlan, files: &[(String, String)]) -> Result<PathBuf, OutputError> {
    // `dir` is always `<date_dir>\<country>\<mode>`, so the mode is its final
    // component: the run id and the committed folder name both come from it.
    let mode = plan
        .dir
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(OutputError::InvalidComponent)?;

    let run = RunDirectory::create(
        &plan.date_dir.join(&plan.country),
        &format!("{mode}-{}", std::process::id()),
    )
    .map_err(|err| OutputError::Io(err.to_string()))?;

    write_bundle(run.path(), files).map_err(|err| OutputError::Io(err.to_string()))?;
    run.commit(mode)
        .map_err(|err| OutputError::Io(err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("output-path-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp root must be creatable");
        dir
    }

    /// The stashes parked in `parent` by this process:
    /// `.{mode}-{pid}-{epoch}.stash` — the park-time epoch makes the exact
    /// name unpredictable, so tests locate the stash by the pid prefix.
    fn own_stashes(parent: &Path, mode: &str) -> Vec<PathBuf> {
        let prefix = format!(".{mode}-{}-", std::process::id());
        std::fs::read_dir(parent)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                let name = path.file_name().unwrap().to_string_lossy();
                name.starts_with(&prefix) && name.ends_with(".stash")
            })
            .collect()
    }

    /// Unix seconds now — the same clock [`take`] stamps into a stash
    /// name, computed independently here so the tests do not lean on the
    /// production helper they are pinning.
    fn epoch_now() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("the clock is past the epoch")
            .as_secs()
    }

    #[test]
    fn replace_targets_the_unsuffixed_date_folder() {
        let root = temp_root("replace-target");

        let resolved = plan(&root, "2026-12-12", "NI", "limpia", OutputStrategy::Replace).unwrap();

        assert_eq!(resolved.date_dir, root.join("2026-12-12"));
        assert_eq!(
            resolved.dir,
            root.join("2026-12-12").join("NI").join("limpia")
        );
        assert_eq!(resolved.country, "NI");
        // `plan` is pure path math: nothing is created before `write_run`.
        assert!(!resolved.date_dir.exists(), "plan must not create anything");
        assert!(
            !resolved.date_dir.join("NI").exists(),
            "plan must not create the country folder"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn replace_rewrites_an_existing_mode_folder() {
        let root = temp_root("replace-rewrite");
        let existing = root.join("2026-12-12").join("NI").join("limpia");
        std::fs::create_dir_all(&existing).unwrap();
        std::fs::write(existing.join("old.xml"), "<viejo/>").unwrap();

        let resolved = plan(&root, "2026-12-12", "NI", "limpia", OutputStrategy::Replace).unwrap();
        let written = write_run(
            &resolved,
            &[
                ("master.xml".to_string(), "<nuevo/>".to_string()),
                ("sales.xml".to_string(), "<ventas/>".to_string()),
            ],
        )
        .unwrap();

        assert_eq!(written, resolved.dir);
        assert!(
            !existing.join("old.xml").exists(),
            "files from the replaced run must be gone"
        );
        assert_eq!(
            std::fs::read_to_string(existing.join("master.xml")).unwrap(),
            "<nuevo/>"
        );
        assert!(existing.join("sales.xml").exists());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn replace_keeps_the_previous_run_when_the_write_fails() {
        let root = temp_root("replace-failure");
        let existing = root.join("2026-12-12").join("NI").join("limpia");
        std::fs::create_dir_all(&existing).unwrap();
        std::fs::write(existing.join("old.xml"), "<viejo/>").unwrap();
        std::fs::write(existing.join("ventas.xml"), "<ventas/>").unwrap();

        let resolved = plan(&root, "2026-12-12", "NI", "limpia", OutputStrategy::Replace).unwrap();
        // `write_bundle` rejects the traversal filename, so the write fails
        // after the target folder was already handled for the rewrite (D1).
        let error = write_run(
            &resolved,
            &[("../escape.xml".to_string(), "<r/>".to_string())],
        )
        .expect_err("a rejected filename must fail the write");
        assert!(
            error.to_string().contains("INVALID_FILENAME"),
            "the failure must come from the rejected filename, got: {error}"
        );

        // The previous run is byte-identical at its original path...
        assert!(existing.is_dir(), "the previous run folder must survive");
        assert_eq!(
            std::fs::read(existing.join("old.xml")).unwrap(),
            b"<viejo/>".to_vec()
        );
        assert_eq!(
            std::fs::read(existing.join("ventas.xml")).unwrap(),
            b"<ventas/>".to_vec()
        );

        // ...and no stash/aside directory is left behind.
        let country_dir = resolved.date_dir.join(&resolved.country);
        let names: Vec<String> = std::fs::read_dir(&country_dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(
            !names.iter().any(|name| name.contains(".stash")),
            "stash/aside directory left behind: {names:?}"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn replace_stash_parks_and_restores_the_existing_folder() {
        let root = temp_root("stash-restore");
        let target = root.join("2026-12-12").join("NI").join("limpia");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("old.xml"), "<viejo/>").unwrap();
        let parent = target.parent().unwrap();

        let stash = ReplaceStash::take(&target)
            .unwrap()
            .expect("an existing folder must be parked");
        assert!(
            !target.exists(),
            "the folder must move aside before the write"
        );
        let parked = own_stashes(parent, "limpia");
        assert_eq!(
            parked.len(),
            1,
            "exactly one stash must be parked, got {parked:?}"
        );
        assert!(
            parked[0].join("old.xml").exists(),
            "the stash must hold the previous run"
        );

        stash.restore().unwrap();
        assert_eq!(
            std::fs::read(target.join("old.xml")).unwrap(),
            b"<viejo/>".to_vec()
        );
        assert!(
            own_stashes(parent, "limpia").is_empty(),
            "the stash must be gone after restore"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn replace_stash_is_skipped_when_the_folder_is_absent() {
        let root = temp_root("stash-absent");
        let target = root.join("2026-12-12").join("NI").join("limpia");

        assert!(
            ReplaceStash::take(&target).unwrap().is_none(),
            "a missing folder must not produce a stash"
        );
        assert!(!target.exists(), "take must not create anything");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn replace_stash_discard_deletes_the_parked_folder() {
        let root = temp_root("stash-discard");
        let target = root.join("2026-12-12").join("NI").join("limpia");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("old.xml"), "<viejo/>").unwrap();
        let parent = target.parent().unwrap();

        let stash = ReplaceStash::take(&target)
            .unwrap()
            .expect("an existing folder must be parked");
        assert_eq!(
            own_stashes(parent, "limpia").len(),
            1,
            "exactly one stash must be parked"
        );
        stash.discard().unwrap();
        assert!(
            own_stashes(parent, "limpia").is_empty(),
            "discard must delete the stash"
        );
        assert!(!target.exists(), "discard must not resurrect the old run");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn new_uses_the_first_date_folder_free_for_that_key() {
        let root = temp_root("new-first-free");
        // The base date holds our key plus another one; `date_1` holds only
        // other keys, so it must not block the choice.
        std::fs::create_dir_all(root.join("2026-12-12").join("NI").join("limpia")).unwrap();
        std::fs::create_dir_all(root.join("2026-12-12").join("HN").join("merge")).unwrap();
        std::fs::create_dir_all(root.join("2026-12-12_1").join("HN").join("limpia")).unwrap();
        std::fs::create_dir_all(root.join("2026-12-12_1").join("NI").join("merge")).unwrap();

        let first = plan(&root, "2026-12-12", "NI", "limpia", OutputStrategy::New).unwrap();
        assert_eq!(first.date_dir, root.join("2026-12-12_1"));
        assert_eq!(
            first.dir,
            root.join("2026-12-12_1").join("NI").join("limpia")
        );

        // Once `date_1` also holds our key, the next free folder is `date_2`.
        std::fs::create_dir_all(root.join("2026-12-12_1").join("NI").join("limpia")).unwrap();
        let second = plan(&root, "2026-12-12", "NI", "limpia", OutputStrategy::New).unwrap();
        assert_eq!(second.date_dir, root.join("2026-12-12_2"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_missing_or_empty_root_is_an_error() {
        let root = temp_root("root-missing");

        let empty = plan(
            Path::new(""),
            "2026-12-12",
            "NI",
            "limpia",
            OutputStrategy::Replace,
        );
        assert_eq!(empty.unwrap_err(), OutputError::RootMissing);

        let missing = root.join("no-existe");
        let result = plan(&missing, "2026-12-12", "NI", "limpia", OutputStrategy::New);
        assert_eq!(result.unwrap_err(), OutputError::RootMissing);
        assert!(!missing.exists(), "plan must not create a missing root");

        // An existing path that is not a directory is also RootMissing.
        let file_root = root.join("archivo.txt");
        std::fs::write(&file_root, "x").unwrap();
        let result = plan(
            &file_root,
            "2026-12-12",
            "NI",
            "limpia",
            OutputStrategy::Replace,
        );
        assert_eq!(result.unwrap_err(), OutputError::RootMissing);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn write_run_leaves_no_staging_directory_behind() {
        let root = temp_root("no-staging");

        let resolved = plan(&root, "2026-12-12", "NI", "limpia", OutputStrategy::Replace).unwrap();
        let written =
            write_run(&resolved, &[("master.xml".to_string(), "<r/>".to_string())]).unwrap();

        assert_eq!(written, resolved.dir);
        assert!(resolved.dir.join("master.xml").exists());
        let country_dir = resolved.date_dir.join(&resolved.country);
        let names: Vec<String> = std::fs::read_dir(&country_dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(
            !names.iter().any(|name| name.starts_with(".limpia-")),
            "staging directory left behind: {names:?}"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn exists_reports_whether_the_key_folder_is_taken() {
        let root = temp_root("exists-key");
        std::fs::create_dir_all(root.join("2026-12-12").join("NI").join("limpia")).unwrap();

        assert!(exists(&root, "2026-12-12", "NI", "limpia"));
        assert!(!exists(&root, "2026-12-12", "NI", "merge"));
        assert!(!exists(&root, "2026-12-12", "HN", "limpia"));
        assert!(!exists(&root, "2026-12-13", "NI", "limpia"));
        assert!(!exists(Path::new(""), "2026-12-12", "NI", "limpia"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn exists_never_probes_outside_the_root_for_invalid_components() {
        let base = temp_root("exists-escape");
        let root = base.join("salida");
        std::fs::create_dir_all(&root).unwrap();
        // Every decoy is placed exactly where the raw join of the invalid
        // input would resolve: if `exists` probed outside the root it would
        // report `true` for each of them.
        std::fs::create_dir_all(base.join("2026-12-12").join("NI").join("limpia")).unwrap();
        std::fs::create_dir_all(
            root.join("2026-12-12")
                .join("NI")
                .join("limpia")
                .join("merge"),
        )
        .unwrap();
        std::fs::create_dir_all(root.join("NI").join("limpia")).unwrap();
        let absolute = base.join("fuera");
        std::fs::create_dir_all(absolute.join("NI").join("limpia")).unwrap();

        assert!(
            !exists(&root, "../2026-12-12", "NI", "limpia"),
            "a traversal date must never be probed"
        );
        assert!(
            !exists(&root, "2026-12-12", "NI", "limpia/merge"),
            "a multi-component mode must never be probed"
        );
        assert!(
            !exists(&root, "", "NI", "limpia"),
            "an empty date must never be probed"
        );
        assert!(
            !exists(&root, &absolute.to_string_lossy(), "NI", "limpia"),
            "an absolute date must never be probed"
        );

        // The valid key at the real location still answers as before.
        std::fs::create_dir_all(root.join("2026-12-12").join("NI").join("limpia")).unwrap();
        assert!(exists(&root, "2026-12-12", "NI", "limpia"));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn plan_rejects_components_that_are_not_single_normal_paths() {
        let root = temp_root("invalid-components");

        let traversal = plan(
            &root,
            "../2026-12-12",
            "NI",
            "limpia",
            OutputStrategy::Replace,
        );
        assert_eq!(traversal.unwrap_err(), OutputError::InvalidComponent);

        let nested = plan(
            &root,
            "2026-12-12",
            "NI",
            "limpia/merge",
            OutputStrategy::Replace,
        );
        assert_eq!(nested.unwrap_err(), OutputError::InvalidComponent);

        let absolute = plan(&root, "/2026-12-12", "NI", "limpia", OutputStrategy::New);
        assert_eq!(absolute.unwrap_err(), OutputError::InvalidComponent);

        let _ = std::fs::remove_dir_all(&root);
    }

    /// Forces a directory's mtime deep into the past (test seam): a real
    /// park is a `rename`, which preserves the folder's original mtime,
    /// so this reproduces a stash whose *content* is days old while its
    /// park time in the name is fresh.
    #[cfg(windows)]
    fn force_mtime_back(path: &Path) {
        let script = format!(
            "(Get-Item -LiteralPath '{}').LastWriteTime = [DateTime]'2000-01-01T00:00:00'",
            path.display().to_string().replace('\'', "''")
        );
        let status = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .status()
            .expect("powershell runs");
        assert!(status.success(), "the stash mtime must be forced back");
    }

    /// Unix twin of [`force_mtime_back`]: a fixed POSIX timestamp.
    #[cfg(unix)]
    fn force_mtime_back(path: &Path) {
        let status = std::process::Command::new("touch")
            .args(["-t", "200001010000", &path.display().to_string()])
            .status()
            .expect("touch runs");
        assert!(status.success(), "the stash mtime must be forced back");
    }

    #[test]
    fn a_failed_discard_after_a_committed_write_still_reports_success() {
        // FIX SOON item 1: once the new run committed, a discard that
        // fails must not turn a landed run into a write failure — the
        // leftover aside stays for the stale sweep. The discard step is
        // injected because the filesystem cannot be forced to fail it
        // after the park (see write_run_with).
        let root = temp_root("discard-after-commit");
        let existing = root.join("2026-12-12").join("NI").join("limpia");
        std::fs::create_dir_all(&existing).unwrap();
        std::fs::write(existing.join("old.xml"), "<viejo/>").unwrap();

        let resolved = plan(&root, "2026-12-12", "NI", "limpia", OutputStrategy::Replace).unwrap();
        let written = write_run_with(
            &resolved,
            &[("master.xml".to_string(), "<nuevo/>".to_string())],
            |_| Err(OutputError::Io("forced discard failure".into())),
        )
        .expect("a discard failure after a committed run must not fail the run");

        assert_eq!(written, resolved.dir);
        assert_eq!(
            std::fs::read(resolved.dir.join("master.xml")).unwrap(),
            b"<nuevo/>".to_vec(),
            "the new run must be in place"
        );
        let parked = own_stashes(&resolved.date_dir.join(&resolved.country), "limpia");
        assert_eq!(
            parked.len(),
            1,
            "exactly one aside must be left, got {parked:?}"
        );
        assert!(
            parked[0].join("old.xml").exists(),
            "the aside the failed discard could not remove is left for the stale sweep"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_concurrent_take_spares_the_live_stash_of_an_old_run() {
        // Park-time defect: a real park is a `rename`, and rename
        // preserves the folder's original mtime — a stash parked from a
        // run written days ago must not read as stale the instant it
        // exists. When a concurrent instance takes the same key during
        // the write window it must spare the live stash, or the parked
        // run becomes unrecoverable if the write then fails.
        let root = temp_root("park-old-run");
        let country_dir = root.join("2026-12-12").join("NI");
        let target = country_dir.join("limpia");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("old.xml"), "<viejo/>").unwrap();
        // The previous run wrote this folder days ago.
        force_mtime_back(&target);

        // Instance A parks the old run (the typical Replace).
        let stash_a = ReplaceStash::take(&target)
            .unwrap()
            .expect("an existing folder must be parked");

        // Instance B takes the same key during A's write window: `dir`
        // is gone (A renamed it away) but the sweep still runs first.
        assert!(
            ReplaceStash::take(&target).unwrap().is_none(),
            "A already parked the target"
        );

        let parked = own_stashes(&country_dir, "limpia");
        assert_eq!(
            parked.len(),
            1,
            "a stash parked moments ago must survive a concurrent take, got {parked:?}"
        );
        assert!(
            parked[0].join("old.xml").exists(),
            "the live stash must still hold the previous run"
        );

        // A's write failed: the previous run must still be recoverable.
        stash_a.restore().unwrap();
        assert_eq!(
            std::fs::read(target.join("old.xml")).unwrap(),
            b"<viejo/>".to_vec()
        );
        assert!(
            own_stashes(&country_dir, "limpia").is_empty(),
            "the restored stash must be gone"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn take_sweeps_a_stash_whose_park_epoch_is_past_the_grace() {
        // A crashed instance's stash carries its park time in the name
        // (`.{mode}-{pid}-{epoch}.stash`): once that epoch is older than
        // STALE_STASH_GRACE the next take for the key removes it — a
        // fresh content mtime (as here) must not keep it alive.
        let root = temp_root("sweep-epoch");
        let country_dir = root.join("2026-12-12").join("NI");
        let stale = country_dir.join(format!(
            ".limpia-414141-{}.stash",
            epoch_now() - STALE_STASH_GRACE.as_secs() - 60
        ));
        std::fs::create_dir_all(&stale).unwrap();
        std::fs::write(stale.join("orfano.xml"), "<orfano/>").unwrap();

        let target = country_dir.join("limpia");
        assert!(
            ReplaceStash::take(&target).unwrap().is_none(),
            "a missing target still sweeps before the existence check"
        );

        assert!(
            !stale.exists(),
            "a stash parked before the grace period must be swept"
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}
