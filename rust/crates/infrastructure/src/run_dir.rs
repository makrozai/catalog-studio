use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunDirError {
    code: &'static str,
    message: String,
}

impl RunDirError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn code(&self) -> &'static str {
        self.code
    }
}

impl std::fmt::Display for RunDirError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for RunDirError {}

/// A run directory that owns its own temporary staging area.
///
/// Nothing is written to the final path until [`RunDirectory::commit`] is
/// called explicitly, so cancelling a run leaves no output behind. There is
/// deliberately no `Drop` commit: dropping without committing produces
/// nothing at the final path.
#[derive(Debug, Clone)]
pub struct RunDirectory {
    root: PathBuf,
    temp: PathBuf,
}

impl RunDirectory {
    pub fn create(root: &Path, run_id: &str) -> Result<RunDirectory, RunDirError> {
        if !valid_run_id(run_id) {
            return Err(RunDirError::new(
                "INVALID_RUN_ID",
                format!("run id must match [A-Za-z0-9_-]{{1,64}}: {run_id:?}"),
            ));
        }

        let temp = root.join(format!(".{run_id}.tmp"));
        if temp.exists() {
            std::fs::remove_dir_all(&temp).map_err(|err| {
                RunDirError::new("CREATE_FAILED", format!("clearing stale run dir: {err}"))
            })?;
        }
        std::fs::create_dir_all(&temp)
            .map_err(|err| RunDirError::new("CREATE_FAILED", format!("creating run dir: {err}")))?;

        Ok(RunDirectory {
            root: root.to_path_buf(),
            temp,
        })
    }

    pub fn path(&self) -> &Path {
        &self.temp
    }

    /// Renames the staged directory to its final name. Refuses any name that
    /// would resolve outside the run root.
    pub fn commit(self, final_name: &str) -> Result<PathBuf, RunDirError> {
        if !is_single_normal_component(final_name) {
            return Err(RunDirError::new(
                "ROOT_ESCAPE",
                format!("final name must stay inside the run root: {final_name:?}"),
            ));
        }

        let target = self.root.join(final_name);
        if target.exists() {
            return Err(RunDirError::new(
                "COMMIT_FAILED",
                format!("target already exists: {}", target.display()),
            ));
        }

        std::fs::rename(&self.temp, &target).map_err(|err| {
            RunDirError::new("COMMIT_FAILED", format!("committing run dir: {err}"))
        })?;
        Ok(target)
    }
}

fn valid_run_id(run_id: &str) -> bool {
    !run_id.is_empty()
        && run_id.len() <= 64
        && run_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn is_single_normal_component(name: &str) -> bool {
    let mut components = Path::new(name).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}
