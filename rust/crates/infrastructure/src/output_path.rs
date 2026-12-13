//! Plans and writes the dated output folder `<root>\<fecha>\<país>\<modo>`
//! (specs S2/S4 of `odd/tasks/output-path.md`): conflict resolution with the
//! `_N` suffix and atomic runs through [`RunDirectory`] staging.

use std::fmt;
use std::path::{Component, Path, PathBuf};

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
/// knows it has to ask before overwriting.
pub fn exists(root: &Path, date: &str, country: &str, mode: &str) -> bool {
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

/// Writes the complete run into `plan.dir` atomically through [`RunDirectory`]
/// staging: any previous content of `plan.dir` is removed first, so `Replace`
/// rewrites and `New` writes into a folder that was free at planning time.
pub fn write_run(plan: &OutputPlan, files: &[(String, String)]) -> Result<PathBuf, OutputError> {
    if plan.dir.exists() {
        std::fs::remove_dir_all(&plan.dir).map_err(|err| OutputError::Io(err.to_string()))?;
    }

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

fn is_single_normal_component(name: &str) -> bool {
    let mut components = Path::new(name).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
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
}
