use crate::{CliCommand, CommandError};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

type Result<T> = std::result::Result<T, CommandError>;

pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// Pass the application-specific directory, including the bundle identifier.
    pub fn new(app_data_dir: impl AsRef<Path>) -> Self {
        Self {
            dir: app_data_dir.as_ref().join("clidb"),
        }
    }

    /// Read-only preview for the parallel desktop build. Never repairs a file.
    pub fn snapshot(&self) -> Result<Vec<CliCommand>> {
        self.read(false)
    }

    pub fn list(&self) -> Result<Vec<CliCommand>> {
        self.read(true)
    }

    fn read(&self, recover: bool) -> Result<Vec<CliCommand>> {
        let content = match fs::read_to_string(self.dir.join("data.json")) {
            Ok(content) => content,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(CommandError::with_detail("errors.saveCli.readFile", e)),
        };
        if content.trim().is_empty() {
            return Ok(Vec::new());
        }
        match serde_json::from_str(&content) {
            Ok(commands) => Ok(commands),
            Err(e) if recover => {
                // Keep the original intact until the backup has succeeded.
                let backup = self.dir.join("data.corrupt.json");
                let temp = Self::stage(&self.dir, content.as_bytes())?;
                let saved = match temp.persist_noclobber(&backup) {
                    Ok(_) => backup,
                    Err(err) if err.error.kind() == ErrorKind::AlreadyExists => {
                        let (_, path) = err.file.keep().map_err(write_error)?;
                        path
                    }
                    Err(err) => return Err(write_error(err)),
                };
                self.write(&[])?;
                let mut error = CommandError::with_detail(
                    "errors.saveCli.deserialize",
                    format!("{e}; backed up to {}", saved.display()),
                );
                error.recovery_backup = Some(saved);
                Err(error)
            }
            Err(e) => Err(CommandError::with_detail("errors.saveCli.deserialize", e)),
        }
    }

    fn stage(dir: &Path, bytes: &[u8]) -> Result<NamedTempFile> {
        let mut temp = tempfile::Builder::new()
            .prefix("data-")
            .suffix(".json")
            .tempfile_in(dir)
            .map_err(write_error)?;
        temp.write_all(bytes).map_err(write_error)?;
        temp.as_file().sync_all().map_err(write_error)?;
        Ok(temp)
    }

    fn write_target(&self) -> Result<PathBuf> {
        let mut path = self.dir.join("data.json");
        // Resolve even a dangling link so the first save creates its target.
        for _ in 0..40 {
            match fs::symlink_metadata(&path) {
                Ok(meta) if meta.is_symlink() => {
                    let link = fs::read_link(&path).map_err(write_error)?;
                    path.pop();
                    path.push(link);
                }
                Ok(_) => return Ok(path),
                Err(e) if e.kind() == ErrorKind::NotFound => return Ok(path),
                Err(e) => return Err(write_error(e)),
            }
        }
        Err(write_error("Too many symbolic links"))
    }

    fn write(&self, commands: &[CliCommand]) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(commands)
            .map_err(|e| CommandError::with_detail("errors.saveCli.serialize", e))?;
        fs::create_dir_all(&self.dir)
            .map_err(|e| CommandError::with_detail("errors.saveCli.createDir", e))?;
        let target = self.write_target()?;
        // Rename must stay on the destination filesystem.
        let parent = target
            .parent()
            .ok_or_else(|| write_error("Invalid data path"))?;
        Self::stage(parent, &bytes)?
            .persist(target)
            .map_err(write_error)?;
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<CliCommand> {
        self.list()?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(not_found)
    }

    pub fn create(&self, command: CliCommand) -> Result<()> {
        command.validate_envs()?;
        let mut commands = self.list()?;
        commands.push(command);
        self.write(&commands)
    }

    pub fn update(&self, command: CliCommand) -> Result<()> {
        command.validate_envs()?;
        let mut commands = self.list()?;
        let entry = commands
            .iter_mut()
            .find(|c| c.id == command.id)
            .ok_or_else(not_found)?;
        *entry = command;
        self.write(&commands)
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let mut commands = self.list()?;
        commands.retain(|c| c.id != id);
        self.write(&commands)
    }

    /// Unknown IDs are ignored. Omitted commands keep their relative order.
    pub fn reorder(&self, ids: &[String]) -> Result<()> {
        let mut remaining = self.list()?;
        let mut ordered = Vec::with_capacity(remaining.len());
        for id in ids {
            if let Some(index) = remaining.iter().position(|c| &c.id == id) {
                ordered.push(remaining.remove(index));
            }
        }
        ordered.extend(remaining);
        self.write(&ordered)
    }
}

fn write_error(error: impl std::fmt::Display) -> CommandError {
    CommandError::with_detail("errors.saveCli.writeFile", error)
}

fn not_found() -> CommandError {
    CommandError::new("errors.saveCli.commandNotFound", None)
}
