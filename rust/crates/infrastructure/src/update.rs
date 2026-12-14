//! Update check and application against the GitHub Releases published for
//! [`RELEASE_REPO`] (specs S1-S5 of `odd/tasks/app-auto-update.md`).
//!
//! Pure I/O and parsing: no Slint types. The composition root passes the
//! running app's version in and delivers the outcome to the event loop.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Repository whose Releases feed the in-app updater.
pub const RELEASE_REPO: &str = "makrozai/catalog-studio";

/// GitHub rejects requests that carry no User-Agent.
const USER_AGENT: &str = "catalog-studio-update-check";

const API_ROOT: &str = "https://api.github.com";
const BROWSER_ROOT: &str = "https://github.com";

/// Marker a failed silent install leaves in the temp dir so the relaunched
/// app can surface the failure instead of swallowing it.
const UPDATE_FAILURE_MARKER: &str = "catalog-studio-update-failure.txt";

/// Marker a failed *automatic* (silent) release check leaves in the temp
/// dir so the next startup can surface it (G2): `announce=false` used to
/// drop the error with no signal at all, so a sustained API failure killed
/// the update feature invisibly. Fixed ASCII file name in temp, written
/// best-effort, consumed once — the same pattern as
/// [`UPDATE_FAILURE_MARKER`]. The payload is written and read only by
/// Rust (UTF-8 end to end, no other process and no system code page in
/// between), so the Spanish message survives verbatim.
const CHECK_FAILURE_MARKER: &str = "catalog-studio-update-check-failure.txt";

/// Marker a startup writes once its window is up (after the first paint)
/// so [`cleanup_stale_update`] can tell a healthy new version from one
/// that died before showing anything (G3). Fixed ASCII file name in temp,
/// written best-effort, consumed once by the cleanup — the same pattern as
/// [`UPDATE_FAILURE_MARKER`].
const STARTUP_HEALTH_MARKER: &str = "catalog-studio-startup-healthy.txt";

/// Every way the update pipeline can fail. The UI renders `Display`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    /// Transport-level failure (DNS, TLS, timeout, connection refused).
    Network(String),
    /// The GitHub API answered with a non-2xx status.
    Http(u16),
    /// The API answered with a body that is not the expected JSON.
    Parse(String),
    /// The downloaded package does not match its published SHA-256.
    ChecksumMismatch {
        name: String,
        expected: String,
        actual: String,
    },
    /// The release ships no `SHA256SUMS.txt` entry for the package: abort
    /// instead of installing an unverifiable binary (spec S5).
    MissingChecksum(String),
    /// Local filesystem or process failure.
    Io(String),
    /// The release has no asset matching this platform/target.
    AssetMissing(String),
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UpdateError::Network(message) => {
                write!(f, "no se pudo contactar con GitHub ({message})")
            }
            UpdateError::Http(code) => write!(f, "GitHub respondió con HTTP {code}"),
            UpdateError::Parse(message) => {
                write!(f, "respuesta ilegible de GitHub ({message})")
            }
            UpdateError::ChecksumMismatch {
                name,
                expected,
                actual,
            } => write!(
                f,
                "el hash SHA-256 de {name} no coincide (esperado {expected}, obtenido {actual})"
            ),
            UpdateError::MissingChecksum(name) => {
                write!(f, "no hay hash publicado para {name}")
            }
            UpdateError::Io(message) => write!(f, "{message}"),
            UpdateError::AssetMissing(tag) => {
                write!(
                    f,
                    "el release {tag} no incluye el paquete de esta plataforma"
                )
            }
        }
    }
}

/// One downloadable asset of a release.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
}

/// The subset of `GET /repos/{repo}/releases/latest` the updater consumes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LatestRelease {
    pub tag_name: String,
    pub assets: Vec<ReleaseAsset>,
}

/// How this running copy was installed: decides which asset to download and
/// how to apply it (spec S3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateTarget {
    /// NSIS install under Program Files: silent installer run.
    Installed,
    /// Standalone exe anywhere else: in-place binary swap.
    Portable,
    /// Non-Windows builds: download the archive and reveal it, never
    /// replace a running binary.
    Archive,
}

/// Blocking HTTPS agent: native-tls (system certificate store, no extra
/// build toolchain) with connect and total budgets so a hung network never
/// pins the update thread.
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .build(),
        )
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(600)))
        .build()
        .new_agent()
}

fn map_ureq_error(error: ureq::Error) -> UpdateError {
    match error {
        ureq::Error::StatusCode(code) => UpdateError::Http(code),
        other => UpdateError::Network(other.to_string()),
    }
}

fn io_error(error: std::io::Error) -> UpdateError {
    UpdateError::Io(error.to_string())
}

/// Reads the newest non-prerelease release from the GitHub API.
pub fn fetch_latest_release() -> Result<LatestRelease, UpdateError> {
    let url = format!("{API_ROOT}/repos/{RELEASE_REPO}/releases/latest");
    let mut response = agent()
        .get(&url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(map_ureq_error)?;
    response
        .body_mut()
        .read_json::<LatestRelease>()
        .map_err(|error| UpdateError::Parse(error.to_string()))
}

/// Parses the API payload; split out of [`fetch_latest_release`] so tests
/// never touch the network.
pub fn parse_latest_release(json: &str) -> Result<LatestRelease, UpdateError> {
    serde_json::from_str(json).map_err(|error| UpdateError::Parse(error.to_string()))
}

/// True when `latest_tag` (e.g. `v0.2.2`) is a strictly newer version than
/// `current` (e.g. `0.2.1`). Leading `v` is ignored, missing components are
/// zero, and equal versions are not "newer".
/// Numeric `[major, minor, patch]` view of a version string: ignores a
/// leading `v`, stops at the first non-digit of a component (so a
/// prerelease suffix counts as its numeric prefix) and treats missing
/// components as zero.
fn version_components(version: &str) -> [u64; 3] {
    let mut components = [0u64; 3];
    let trimmed = version.trim().trim_start_matches(['v', 'V']);
    for (index, part) in trimmed.split('.').take(3).enumerate() {
        let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
        components[index] = digits.parse().unwrap_or(0);
    }
    components
}

pub fn is_newer(latest_tag: &str, current: &str) -> bool {
    version_components(latest_tag) > version_components(current)
}

/// Returns the newer tag when the release feed has one, `Ok(None)` when the
/// running `current_version` is already the latest.
pub fn check_for_update(current_version: &str) -> Result<Option<String>, UpdateError> {
    let release = fetch_latest_release()?;
    if is_newer(&release.tag_name, current_version) {
        Ok(Some(release.tag_name))
    } else {
        Ok(None)
    }
}

/// Parses a `SHA256SUMS.txt` (`<hash>  <filename>` per line) into a map
/// keyed by asset name.
pub fn parse_checksums(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let hash = fields.next()?;
            let name = fields.next()?;
            Some((name.to_string(), hash.to_string()))
        })
        .collect()
}

/// SHA-256 of a file as lowercase hex.
pub fn sha256_hex(path: &Path) -> Result<String, UpdateError> {
    use std::io::Read;

    let mut file = std::fs::File::open(path).map_err(io_error)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(io_error)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// Picks the asset this target must download.
pub fn select_asset(
    release: &LatestRelease,
    target: UpdateTarget,
) -> Result<&ReleaseAsset, UpdateError> {
    let candidates: Vec<&ReleaseAsset> = release
        .assets
        .iter()
        .filter(|asset| match target {
            UpdateTarget::Installed => asset.name.contains("Setup") && asset.name.ends_with(".exe"),
            UpdateTarget::Portable => {
                asset.name.ends_with("-windows-x64.exe") && !asset.name.contains("Setup")
            }
            UpdateTarget::Archive => asset.name.ends_with("-linux-x64.tar.gz"),
        })
        .collect();
    candidates
        .first()
        .copied()
        .ok_or_else(|| UpdateError::AssetMissing(release.tag_name.clone()))
}

/// Direct URL of the release's `SHA256SUMS.txt`.
pub fn checksums_url(tag: &str) -> String {
    format!("{BROWSER_ROOT}/{RELEASE_REPO}/releases/download/{tag}/SHA256SUMS.txt")
}

/// How the running copy was installed (see [`UpdateTarget`]): under
/// `Program Files` it is an NSIS install, anywhere else on Windows it is a
/// standalone exe, and off Windows it is always the archive flow.
pub fn install_target() -> UpdateTarget {
    #[cfg(windows)]
    {
        if let Ok(exe) = std::env::current_exe() {
            for key in ["ProgramFiles", "ProgramFiles(x86)"] {
                if let Ok(dir) = std::env::var(key)
                    && !dir.is_empty()
                    && exe.starts_with(Path::new(&dir))
                {
                    return UpdateTarget::Installed;
                }
            }
        }
        UpdateTarget::Portable
    }
    #[cfg(not(windows))]
    {
        UpdateTarget::Archive
    }
}

/// Whether a successful apply hands the machine over to a restarted
/// process. The Windows flows do (silent installer or swapped exe); the
/// Archive flow only reveals the downloaded package, so the app must stay
/// alive for the user to read where it went (spec S3).
pub fn apply_restarts_app(target: UpdateTarget) -> bool {
    target != UpdateTarget::Archive
}

/// The network and apply steps [`run_update`] performs, behind a seam so
/// the verify-before-apply gate (spec S5) can be driven with canned
/// feed/checksum/asset bytes in tests, without any network or installer.
/// Production runs against [`LiveTransport`], which is the previous
/// behavior one call per step.
trait UpdateTransport {
    /// The newest release of the feed.
    fn fetch_release(&self) -> Result<LatestRelease, UpdateError>;
    /// A small text asset (the checksum file).
    fn download_text(&self, url: &str) -> Result<String, UpdateError>;
    /// Streams an asset to `dest`.
    fn download_file(&self, url: &str, dest: &Path) -> Result<(), UpdateError>;
    /// How the running copy was installed.
    fn target(&self) -> UpdateTarget;
    /// Applies the verified package; only ever reached after the gate
    /// passed (spec S5).
    fn apply(
        &self,
        target: UpdateTarget,
        staging: &Path,
        asset_name: &str,
    ) -> Result<String, UpdateError>;
}

/// The real transport: GitHub over HTTPS plus the apply dispatch.
struct LiveTransport;

impl UpdateTransport for LiveTransport {
    fn fetch_release(&self) -> Result<LatestRelease, UpdateError> {
        fetch_latest_release()
    }
    fn download_text(&self, url: &str) -> Result<String, UpdateError> {
        download_text(url)
    }
    fn download_file(&self, url: &str, dest: &Path) -> Result<(), UpdateError> {
        download_file(url, dest)
    }
    fn target(&self) -> UpdateTarget {
        install_target()
    }
    fn apply(
        &self,
        target: UpdateTarget,
        staging: &Path,
        asset_name: &str,
    ) -> Result<String, UpdateError> {
        match target {
            UpdateTarget::Installed => apply_installer(staging),
            UpdateTarget::Portable => apply_portable(staging),
            UpdateTarget::Archive => apply_archive(staging, asset_name),
        }
    }
}

/// Downloads the package for `tag`, verifies it against the published
/// SHA-256 and applies it. Returns the user-facing status message; on `Ok`
/// the caller quits the event loop only when [`apply_restarts_app`] says
/// this target really takes over (the installer or the replacement binary),
/// otherwise it keeps running so the status line stays readable.
pub fn run_update(tag: &str) -> Result<String, UpdateError> {
    run_update_with(tag, &LiveTransport)
}

/// [`run_update`] with the transport injected: every network and apply
/// step goes through `transport`, so the order "verify SHA-256 → abort
/// before applying" is testable offline (spec S5, G1).
fn run_update_with(tag: &str, transport: &impl UpdateTransport) -> Result<String, UpdateError> {
    let release = transport.fetch_release()?;
    if release.tag_name != tag {
        // The dialog was built from an older feed: never apply a package
        // the user was not shown.
        return Err(UpdateError::Parse(format!(
            "el release cambió a {} durante la actualización",
            release.tag_name
        )));
    }
    let target = transport.target();
    let asset = select_asset(&release, target)?.clone();

    let sums = parse_checksums(&transport.download_text(&checksums_url(tag))?);
    let expected = sums
        .get(&asset.name)
        .cloned()
        .ok_or_else(|| UpdateError::MissingChecksum(asset.name.clone()))?;

    let staging = staging_path(&asset.name);
    transport.download_file(&asset.browser_download_url, &staging)?;
    let actual = sha256_hex(&staging)?;
    if !actual.eq_ignore_ascii_case(&expected) {
        let _ = std::fs::remove_file(&staging);
        return Err(UpdateError::ChecksumMismatch {
            name: asset.name.clone(),
            expected,
            actual,
        });
    }

    transport.apply(target, &staging, &asset.name)
}

/// Where the download is staged: `<temp>\catalog-studio-update-<pid>-<rand>-<asset>`.
/// The pid and the nanosecond timestamp keep another local process from
/// pre-creating the file at a name derived only from the published asset.
fn staging_path(asset: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "catalog-studio-update-{}-{nanos:x}-{asset}",
        std::process::id()
    ))
}

/// Fetches a small text asset (the checksum file).
fn download_text(url: &str) -> Result<String, UpdateError> {
    let mut response = agent()
        .get(url)
        .header("User-Agent", USER_AGENT)
        .call()
        .map_err(map_ureq_error)?;
    response
        .body_mut()
        .read_to_string()
        .map_err(|error| UpdateError::Network(error.to_string()))
}

/// Streams an asset to `dest`.
fn download_file(url: &str, dest: &Path) -> Result<(), UpdateError> {
    let mut response = agent()
        .get(url)
        .header("User-Agent", USER_AGENT)
        .call()
        .map_err(map_ureq_error)?;
    let mut reader = response.body_mut().as_reader();
    let mut file = std::fs::File::create(dest).map_err(io_error)?;
    std::io::copy(&mut reader, &mut file).map_err(io_error)?;
    Ok(())
}

/// Installed copy (NSIS): hand the verified setup to PowerShell, which waits
/// for this process to exit, runs the installer silently and relaunches the
/// installed exe. The caller must quit the event loop right after `Ok`.
fn apply_installer(setup: &Path) -> Result<String, UpdateError> {
    let exe = std::env::current_exe().map_err(io_error)?;
    let marker = std::env::temp_dir().join(UPDATE_FAILURE_MARKER);
    // A marker from an older attempt must not masquerade as this run's.
    let _ = std::fs::remove_file(&marker);
    // The relaunch is unconditional: a failed install (UAC denied, file
    // locked, disk error) must not leave the user without the app. On a
    // non-zero exit the script records `install-failed:<code>` — ASCII on
    // purpose, so the system code page can never make it unreadable — and
    // the next startup surfaces it through [`take_update_failure`].
    let script = format!(
        "Wait-Process -Id {pid}; \
         $p = Start-Process -FilePath '{setup}' -ArgumentList '/S' -Wait -PassThru; \
         if ($p.ExitCode -ne 0) {{ Set-Content -Path '{marker}' -Value ('install-failed:' + $p.ExitCode) }}; \
         Start-Process -FilePath '{exe}'",
        pid = std::process::id(),
        setup = ps_quote(setup),
        marker = ps_quote(&marker),
        exe = ps_quote(&exe),
    );
    std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .spawn()
        .map_err(io_error)?;
    // The setup stays in the temp dir on purpose: PowerShell reads it after
    // this process exits, so deleting it here would race the installer.
    Ok("Actualización aplicada: la app se cierra y vuelve a abrir actualizada.".into())
}

/// Consumes the marker a failed silent install left behind, returning its
/// message; `None` when the last update ran clean. A marker this call can
/// read is removed in the same call — the read is lossy, so even a marker
/// this build cannot decode reports something — so the failure is reported
/// on the next startup and never repeats. A marker that cannot be read
/// stays on disk and is retried on the next startup: it reports `None`
/// until a read succeeds.
///
/// The script writes the ASCII record `install-failed:<code>`; the
/// user-facing Spanish text is built here, where the encoding is known to be
/// UTF-8.
pub fn take_update_failure() -> Option<String> {
    let marker = std::env::temp_dir().join(UPDATE_FAILURE_MARKER);
    let bytes = std::fs::read(&marker).ok()?;
    let _ = std::fs::remove_file(&marker);
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    match text.strip_prefix("install-failed:") {
        Some(code) => Some(format!("el instalador terminó con código {code}")),
        None => Some(text.to_string()),
    }
}

/// Records the last automatic (silent) check failure so the next startup
/// can surface it (G2). Best effort: a marker that cannot be written must
/// never break the check itself, and only the silent arm calls this — a
/// manual check reports inline and stays a one-shot message.
pub fn record_check_failure(error: &UpdateError) {
    let marker = std::env::temp_dir().join(CHECK_FAILURE_MARKER);
    let _ = std::fs::write(&marker, error.to_string());
}

/// Drops any recorded check failure: a check that answered (a new version
/// offered or the latest confirmed) clears the signal instead of letting
/// the next startup replay a stale one.
pub fn clear_check_failure() {
    let _ = std::fs::remove_file(std::env::temp_dir().join(CHECK_FAILURE_MARKER));
}

/// Consumes the recorded check failure, returning its message; `None` when
/// no silent check failed since the last answer. A marker this call can
/// read is removed in the same call — the read is lossy, so even a marker
/// this build cannot decode reports something — so the failure is reported
/// on the next startup and never repeats. A marker that cannot be read
/// stays on disk and is retried on the next startup: it reports `None`
/// until a read succeeds.
pub fn take_check_failure() -> Option<String> {
    let marker = std::env::temp_dir().join(CHECK_FAILURE_MARKER);
    let bytes = std::fs::read(&marker).ok()?;
    let _ = std::fs::remove_file(&marker);
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

/// Quotes a path for embedding in a PowerShell single-quoted literal.
fn ps_quote(path: &Path) -> String {
    path.display().to_string().replace('\'', "''")
}

/// Standalone exe: move the running binary aside, drop the verified one in
/// its place and start it. The `.old.exe` is removed by the new process on
/// its next startup (see [`cleanup_stale_update`]).
fn apply_portable(new_exe: &Path) -> Result<String, UpdateError> {
    let current = std::env::current_exe().map_err(io_error)?;
    let dir = current
        .parent()
        .ok_or_else(|| UpdateError::Io("no se pudo determinar la carpeta de la app".into()))?;
    let stale = dir.join(format!(
        "{}.old.exe",
        current.file_stem().unwrap_or_default().to_string_lossy()
    ));
    if stale.exists() {
        let _ = std::fs::remove_file(&stale);
    }
    // Renaming a running image is allowed on Windows; the copy then lands on
    // the now-free original path.
    std::fs::rename(&current, &stale).map_err(io_error)?;
    if let Err(error) = std::fs::copy(new_exe, &current) {
        let _ = std::fs::rename(&stale, &current);
        return Err(UpdateError::Io(format!(
            "no se pudo reemplazar el binario: {error}"
        )));
    }
    let _ = std::fs::remove_file(new_exe);
    match std::process::Command::new(&current)
        .current_dir(dir)
        .spawn()
    {
        Ok(_) => Ok("Actualización aplicada: la app se reinicia.".into()),
        Err(error) => Err(UpdateError::Io(format!(
            "el binario se reemplazó pero no se pudo reiniciar la app ({error}); ábrelo de nuevo"
        ))),
    }
}

/// Off Windows: drop the verified archive in the user's Downloads and
/// reveal it; replacing a running binary is deliberately never attempted
/// (spec S3).
fn apply_archive(package: &Path, name: &str) -> Result<String, UpdateError> {
    let home = std::env::var("HOME")
        .map_err(|_| UpdateError::Io("no se encontró la carpeta de usuario".into()))?;
    let downloads = Path::new(&home).join("Downloads");
    std::fs::create_dir_all(&downloads).map_err(io_error)?;
    let destination = downloads.join(name);
    std::fs::copy(package, &destination).map_err(io_error)?;
    let _ = std::fs::remove_file(package);
    open_path(&downloads)?;
    Ok(format!(
        "Paquete descargado en {}; actualiza el binario manualmente.",
        destination.display()
    ))
}

/// Reveals a folder with the OS file manager.
fn open_path(target: &Path) -> Result<(), UpdateError> {
    #[cfg(windows)]
    let mut command = {
        let mut command = std::process::Command::new("cmd");
        command.args(["/c", "start", "", &target.display().to_string()]);
        command
    };
    #[cfg(target_os = "linux")]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(target);
        command
    };
    #[cfg(not(any(windows, target_os = "linux")))]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg(target);
        command
    };
    command.spawn().map_err(io_error)?;
    Ok(())
}

/// Records that this startup reached its first paint: called from the
/// startup timer in `run()` right before [`cleanup_stale_update`]. Best
/// effort, ASCII payload — a marker that cannot be written only means the
/// rollback copy stays for manual recovery, never an error the user sees.
pub fn record_startup_health() {
    let marker = std::env::temp_dir().join(STARTUP_HEALTH_MARKER);
    let _ = std::fs::write(&marker, "healthy");
}

/// Consumes the startup health marker: `true` only when this very startup
/// recorded that its UI is up. Read once, so a later cleanup can never
/// trust a marker from an older run.
fn take_startup_health() -> bool {
    let marker = std::env::temp_dir().join(STARTUP_HEALTH_MARKER);
    let Ok(bytes) = std::fs::read(&marker) else {
        return false;
    };
    let _ = std::fs::remove_file(&marker);
    !String::from_utf8_lossy(&bytes).trim().is_empty()
}

/// Removes the `.old.exe` a previous portable swap left behind — but only
/// when this startup already proved it can paint: the health marker is
/// written first (see [`record_startup_health`]), so a new version that
/// dies before the first paint never reaches this point and keeps the
/// rollback copy for manual recovery (G3).
///
/// Limits (documented on purpose): this is NOT an automatic rollback.
/// Once the marker is consumed the previous binary is gone, so a version
/// that fails *later* (after its first paint) has no automatic restore —
/// full automatic rollback stays out of scope; recovery is manual from the
/// `.old.exe` while it exists.
///
/// Best effort: the previous process may still hold the file, in which
/// case the next startup retries.
pub fn cleanup_stale_update() {
    if !take_startup_health() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let (Some(dir), Some(stem)) = (exe.parent(), exe.file_stem()) else {
        return;
    };
    let stale = dir.join(format!("{}.old.exe", stem.to_string_lossy()));
    if !stale.exists() {
        return;
    }
    for _ in 0..3 {
        if std::fs::remove_file(&stale).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_strictly_newer_release_is_detected() {
        assert!(is_newer("v0.2.2", "0.2.1"));
        assert!(is_newer("0.2.2", "0.2.1"));
        assert!(is_newer("v1.0.0", "0.9.9"));
    }

    #[test]
    fn equal_or_older_releases_are_not_newer() {
        assert!(!is_newer("v0.2.1", "0.2.1"));
        assert!(!is_newer("0.2.1", "0.2.1"));
        assert!(!is_newer("v0.1.0", "0.2.1"));
        assert!(!is_newer("v0.2.1", "0.10.0"));
    }

    #[test]
    fn version_components_compare_numerically_not_lexically() {
        assert!(is_newer("v0.2.10", "0.2.9"));
        assert!(is_newer("v0.10.0", "0.9.9"));
    }

    #[test]
    fn parses_a_latest_release_payload() {
        let json = r#"{
            "tag_name": "v0.2.2",
            "assets": [
                {
                    "name": "Catalog-Studio-Setup-v0.2.2.x64.exe",
                    "browser_download_url": "https://github.com/makrozai/catalog-studio/releases/download/v0.2.2/Catalog-Studio-Setup-v0.2.2.x64.exe"
                },
                {
                    "name": "Catalog-Studio-v0.2.2-windows-x64.exe",
                    "browser_download_url": "https://github.com/makrozai/catalog-studio/releases/download/v0.2.2/Catalog-Studio-v0.2.2-windows-x64.exe"
                }
            ]
        }"#;
        let release = parse_latest_release(json).expect("payload parses");
        assert_eq!(release.tag_name, "v0.2.2");
        assert_eq!(release.assets.len(), 2);
        assert_eq!(
            release.assets[0].name,
            "Catalog-Studio-Setup-v0.2.2.x64.exe"
        );
    }

    #[test]
    fn a_body_that_is_not_the_expected_json_is_a_parse_error() {
        let error = parse_latest_release("<html>rate limited</html>").unwrap_err();
        assert!(matches!(error, UpdateError::Parse(_)), "got {error:?}");
    }

    #[test]
    fn checksums_are_keyed_by_asset_name() {
        let text = "aaaa  Catalog-Studio-v0.2.2-windows-x64.exe\n\
                    bbbb  Catalog-Studio-Setup-v0.2.2.x64.exe\n";
        let sums = parse_checksums(text);
        assert_eq!(sums.len(), 2);
        assert_eq!(
            sums.get("Catalog-Studio-v0.2.2-windows-x64.exe")
                .map(String::as_str),
            Some("aaaa")
        );
    }

    #[test]
    fn sha256_of_a_file_matches_the_known_digest() {
        let dir =
            std::env::temp_dir().join(format!("catalog-studio-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("abc.txt");
        let mut file = std::fs::File::create(&path).expect("temp file");
        file.write_all(b"abc").expect("write");
        drop(file);

        let digest = sha256_hex(&path).expect("hash");
        assert_eq!(
            digest,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_staging_path_is_not_guessable_from_the_asset_name() {
        // Another local process could pre-create a file at a name derived
        // only from the published asset; the staging path must carry a
        // pid + random part nobody can predict.
        let asset = "Catalog-Studio-v0.2.2-windows-x64.exe";
        let path = staging_path(asset);
        let name = path
            .file_name()
            .expect("staging path has a file name")
            .to_string_lossy()
            .into_owned();

        let guessable = format!("catalog-studio-update-{asset}");
        assert_ne!(
            name, guessable,
            "the published asset name alone must not predict the staging file"
        );

        let prefix = format!("catalog-studio-update-{}-", std::process::id());
        let suffix = format!("-{asset}");
        let random = name
            .strip_prefix(prefix.as_str())
            .and_then(|rest| rest.strip_suffix(suffix.as_str()))
            .unwrap_or_else(|| panic!("expected {prefix}<random>{suffix}, got {name}"));
        assert!(!random.is_empty(), "the random part must not be empty");
        assert!(
            random.chars().all(|c| c.is_ascii_hexdigit()),
            "unexpected random part {random}"
        );
        assert_eq!(
            path.parent(),
            Some(std::env::temp_dir().as_path()),
            "the staging file stays in the temp dir"
        );
    }

    fn release_with_all_assets() -> LatestRelease {
        let asset = |name: &str| ReleaseAsset {
            name: name.to_string(),
            browser_download_url: format!("https://example.invalid/{name}"),
        };
        LatestRelease {
            tag_name: "v0.2.2".to_string(),
            assets: vec![
                asset("Catalog-Studio-v0.2.2-windows-x64.zip"),
                asset("Catalog-Studio-v0.2.2-windows-x64.exe"),
                asset("Catalog-Studio-Setup-v0.2.2.x64.exe"),
                asset("Catalog-Studio-v0.2.2-linux-x64.tar.gz"),
            ],
        }
    }

    #[test]
    fn each_target_selects_its_own_package() {
        let release = release_with_all_assets();
        let installed = select_asset(&release, UpdateTarget::Installed).expect("setup");
        assert_eq!(installed.name, "Catalog-Studio-Setup-v0.2.2.x64.exe");

        let portable = select_asset(&release, UpdateTarget::Portable).expect("exe");
        assert_eq!(portable.name, "Catalog-Studio-v0.2.2-windows-x64.exe");

        let archive = select_asset(&release, UpdateTarget::Archive).expect("tarball");
        assert_eq!(archive.name, "Catalog-Studio-v0.2.2-linux-x64.tar.gz");
    }

    #[test]
    fn a_release_without_the_expected_asset_is_an_error() {
        let mut release = release_with_all_assets();
        release
            .assets
            .retain(|asset| !asset.name.ends_with("-windows-x64.exe"));
        let error = select_asset(&release, UpdateTarget::Portable).unwrap_err();
        assert!(
            matches!(error, UpdateError::AssetMissing(_)),
            "got {error:?}"
        );
    }

    #[test]
    fn checksums_url_points_at_the_tag() {
        assert_eq!(
            checksums_url("v0.2.2"),
            "https://github.com/makrozai/catalog-studio/releases/download/v0.2.2/SHA256SUMS.txt"
        );
    }

    #[test]
    fn an_untouched_install_reports_no_update() {
        // The comparison is the whole gate: same version must not offer an
        // update even when the feed answers.
        assert!(!is_newer("v0.2.2", "0.2.2"));
    }

    /// The marker contract end to end. All marker scenarios live in ONE
    /// sequential test: they share the fixed production path that
    /// [`take_update_failure`] reads, so parallel test threads would race.
    #[test]
    fn a_failed_install_marker_is_surfaced_once_and_then_consumed() {
        let marker = std::env::temp_dir().join(UPDATE_FAILURE_MARKER);
        let _ = std::fs::remove_file(&marker);
        assert!(
            take_update_failure().is_none(),
            "without a marker there is no failure to report"
        );

        std::fs::write(&marker, "install-failed:1\n").expect("marker");
        let reported = take_update_failure().expect("marker is read");
        assert_eq!(
            reported, "el instalador terminó con código 1",
            "the exit code must reach the user in Spanish"
        );
        assert!(
            take_update_failure().is_none(),
            "the marker is consumed so the failure is never reported twice"
        );

        // Bytes from another code page: lossy read, but the file must go,
        // otherwise an unreadable marker would block every later startup.
        std::fs::write(&marker, [0xF3u8, 0xED, b'x']).expect("marker");
        assert!(
            take_update_failure().is_some(),
            "an unparsable marker still reports something"
        );
        assert!(
            !marker.exists(),
            "a marker that cannot be parsed must not survive to the next startup"
        );

        // Windows: run the very `Set-Content` write the detached installer
        // script performs and read it back through the production parser, so
        // a non-ASCII payload (which PowerShell 5.1 stores in the ANSI code
        // page and a strict UTF-8 read then rejects) cannot slip in.
        #[cfg(windows)]
        {
            let script = format!(
                "Set-Content -Path '{}' -Value ('install-failed:' + 7)",
                ps_quote(&marker)
            );
            let status = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                .status()
                .expect("powershell runs");
            assert!(status.success(), "the marker write must succeed");

            let bytes = std::fs::read(&marker).expect("marker exists");
            assert!(
                bytes.is_ascii(),
                "the marker must stay ASCII whatever the system code page is: {bytes:?}"
            );
            assert_eq!(
                take_update_failure().as_deref(),
                Some("el instalador terminó con código 7"),
                "the production write path must decode through the production read path"
            );
        }
    }

    /// Canned transport for the S5 gate: a fixed feed, checksum file and
    /// asset bytes, plus the flag the `apply` arm raises — so a test can
    /// prove the pipeline aborted before applying anything, offline.
    struct FakeTransport {
        release: LatestRelease,
        sums: String,
        asset_bytes: Vec<u8>,
        applied: std::cell::Cell<bool>,
    }

    impl FakeTransport {
        fn new(release: LatestRelease, sums: &str, asset_bytes: &[u8]) -> Self {
            Self {
                release,
                sums: sums.to_string(),
                asset_bytes: asset_bytes.to_vec(),
                applied: std::cell::Cell::new(false),
            }
        }
    }

    impl UpdateTransport for FakeTransport {
        fn fetch_release(&self) -> Result<LatestRelease, UpdateError> {
            Ok(self.release.clone())
        }
        fn download_text(&self, _url: &str) -> Result<String, UpdateError> {
            Ok(self.sums.clone())
        }
        fn download_file(&self, _url: &str, dest: &Path) -> Result<(), UpdateError> {
            std::fs::write(dest, &self.asset_bytes).map_err(io_error)
        }
        fn target(&self) -> UpdateTarget {
            UpdateTarget::Portable
        }
        fn apply(
            &self,
            _target: UpdateTarget,
            _staging: &Path,
            _asset_name: &str,
        ) -> Result<String, UpdateError> {
            self.applied.set(true);
            Ok("aplicado".into())
        }
    }

    // ---- S5 gate (G1): verify before apply, offline ----

    #[test]
    fn a_checksum_mismatch_aborts_before_anything_is_applied() {
        // S5: the downloaded bytes are verified against SHA256SUMS.txt
        // before the apply step runs — a tampered package never reaches it.
        let asset = "Catalog-Studio-v0.2.2-windows-x64.exe";
        let published = "0".repeat(64);
        let transport = FakeTransport::new(
            release_with_all_assets(),
            &format!("{published}  {asset}\n"),
            b"tampered bytes",
        );

        let error = run_update_with("v0.2.2", &transport).unwrap_err();
        match error {
            UpdateError::ChecksumMismatch {
                name,
                expected,
                actual,
            } => {
                assert_eq!(name, asset);
                assert_eq!(
                    expected, published,
                    "the published hash must be the one compared"
                );
                assert_ne!(
                    actual, expected,
                    "the real hash of the bytes must differ from the published one"
                );
            }
            other => panic!("expected ChecksumMismatch, got {other:?}"),
        }
        assert!(
            !transport.applied.get(),
            "a failed verification must never apply the package"
        );
    }

    #[test]
    fn an_asset_without_a_published_checksum_aborts_before_anything_is_applied() {
        // S5: no entry in SHA256SUMS.txt means the package cannot be
        // verified, so the run stops before the apply step.
        let sums = "aaaa  Catalog-Studio-Setup-v0.2.2.x64.exe\n";
        let transport = FakeTransport::new(release_with_all_assets(), sums, b"unverifiable bytes");

        let error = run_update_with("v0.2.2", &transport).unwrap_err();
        match error {
            UpdateError::MissingChecksum(name) => {
                assert_eq!(
                    name, "Catalog-Studio-v0.2.2-windows-x64.exe",
                    "the missing entry must name the asset this target downloads"
                );
            }
            other => panic!("expected MissingChecksum, got {other:?}"),
        }
        assert!(
            !transport.applied.get(),
            "an unverifiable package must never be applied"
        );
    }

    #[test]
    fn a_release_tag_that_differs_from_the_one_the_dialog_showed_aborts() {
        // The dialog was built from an older feed: never apply a package
        // the user was not shown.
        let mut release = release_with_all_assets();
        release.tag_name = "v0.9.9".to_string();
        let transport = FakeTransport::new(
            release,
            "0000  Catalog-Studio-v0.2.2-windows-x64.exe\n",
            b"",
        );

        let error = run_update_with("v0.2.2", &transport).unwrap_err();
        match error {
            UpdateError::Parse(message) => {
                assert!(
                    message.contains("v0.9.9"),
                    "the message must name the release the feed moved to: {message}"
                );
            }
            other => panic!("expected Parse, got {other:?}"),
        }
        assert!(
            !transport.applied.get(),
            "a release the dialog never showed must never be applied"
        );
    }

    /// The automatic-check failure marker end to end (G2): written on a
    /// silent failure, surfaced once, and cleared by a later answer. All
    /// scenarios live in ONE sequential test because they share the fixed
    /// production path [`take_check_failure`] reads, so parallel test
    /// threads would race.
    #[test]
    fn a_silent_check_failure_is_recorded_once_and_cleared_by_a_later_answer() {
        let marker = std::env::temp_dir().join(CHECK_FAILURE_MARKER);
        let _ = std::fs::remove_file(&marker);
        assert!(
            CHECK_FAILURE_MARKER.is_ascii(),
            "the marker file name must stay ASCII whatever the system code page is"
        );
        assert!(
            take_check_failure().is_none(),
            "without a marker there is nothing to report"
        );

        record_check_failure(&UpdateError::Http(403));
        assert_eq!(
            take_check_failure().as_deref(),
            Some("GitHub respondió con HTTP 403"),
            "the recorded failure must reach the user in Spanish"
        );
        assert!(
            take_check_failure().is_none(),
            "the marker is consumed so the failure is never reported twice"
        );

        // A check that answered (up to date, or a new version offered)
        // clears a previously recorded failure instead of replaying it.
        record_check_failure(&UpdateError::Network("rate limited".into()));
        clear_check_failure();
        assert!(
            take_check_failure().is_none(),
            "a later answer must clear the recorded failure"
        );

        // An empty marker reports nothing but still goes away: a marker
        // this build cannot parse must not survive to block later startups.
        std::fs::write(&marker, "   \n").expect("marker");
        assert!(take_check_failure().is_none());
        assert!(
            !marker.exists(),
            "an empty marker must not survive to the next startup"
        );
    }

    /// The health-gated stale-binary cleanup end to end (G3): one
    /// sequential test because it shares the fixed production paths — the
    /// health marker in temp and the `.old.exe` beside the running binary
    /// (here: this test executable).
    #[test]
    fn the_stale_binary_survives_until_a_healthy_startup_consumes_the_marker() {
        let exe = std::env::current_exe().expect("test executable path");
        let stale = exe
            .parent()
            .expect("test executable has a folder")
            .join(format!(
                "{}.old.exe",
                exe.file_stem().unwrap_or_default().to_string_lossy()
            ));
        let marker = std::env::temp_dir().join(STARTUP_HEALTH_MARKER);
        let _ = std::fs::remove_file(&stale);
        let _ = std::fs::remove_file(&marker);

        // No marker: the cleanup must leave the rollback copy alone, so a
        // new version that dies on startup keeps `.old.exe` for manual
        // recovery.
        std::fs::write(&stale, b"previous binary").expect("stale copy");
        cleanup_stale_update();
        assert!(
            stale.exists(),
            "without a health marker the stale binary must survive"
        );

        // Marker present (written by a startup that painted) => removed.
        record_startup_health();
        assert!(marker.exists(), "a healthy startup must record its marker");
        cleanup_stale_update();
        assert!(
            !stale.exists(),
            "with the marker present the stale binary must be removed"
        );
        assert!(
            !marker.exists(),
            "the cleanup consumes the marker instead of trusting a stale one"
        );

        // The next healthy startup refreshes it, and the next cleanup
        // consumes it again — write/read stay paired.
        record_startup_health();
        assert!(marker.exists(), "the marker is refreshed every startup");
        cleanup_stale_update();
        assert!(!marker.exists(), "every cleanup consumes the marker");

        let _ = std::fs::remove_file(&stale);
        let _ = std::fs::remove_file(&marker);
    }

    #[test]
    fn the_three_update_markers_stay_ascii_and_distinct() {
        // G2+G3: three fixed marker files share the temp dir — an ASCII
        // name keeps them readable whatever the system code page is, and
        // distinct names keep one feature's consume-once read from eating
        // another feature's signal.
        let markers = [
            UPDATE_FAILURE_MARKER,
            CHECK_FAILURE_MARKER,
            STARTUP_HEALTH_MARKER,
        ];
        for marker in markers {
            assert!(
                marker.is_ascii(),
                "marker file names must stay ASCII: {marker}"
            );
        }
        assert_ne!(
            markers[0], markers[1],
            "the install-failure and check-failure markers must not collide"
        );
        assert_ne!(
            markers[0], markers[2],
            "the install-failure and health markers must not collide"
        );
        assert_ne!(
            markers[1], markers[2],
            "the check-failure and health markers must not collide"
        );
    }

    #[test]
    fn only_the_flows_that_relaunch_may_quit_the_app() {
        assert!(apply_restarts_app(UpdateTarget::Installed));
        assert!(apply_restarts_app(UpdateTarget::Portable));
        assert!(
            !apply_restarts_app(UpdateTarget::Archive),
            "the archive flow reveals the package and must keep the app running (S3)"
        );
    }

    #[test]
    #[ignore = "hits the network; run with --ignored to smoke-test the live feed"]
    fn fetches_the_real_release_feed() {
        let release = fetch_latest_release().expect("the public feed answers");
        assert!(
            release.tag_name.starts_with('v'),
            "tag: {}",
            release.tag_name
        );
        assert!(!release.assets.is_empty(), "release ships assets");

        // The whole gate end to end: an old version is offered the update,
        // a hypothetical newer one is not.
        let offered = check_for_update("0.1.0").expect("check runs");
        assert_eq!(offered.as_deref(), Some(release.tag_name.as_str()));
        let up_to_date = check_for_update("99.0.0").expect("check runs");
        assert!(up_to_date.is_none(), "a newer local version never updates");
    }
}
