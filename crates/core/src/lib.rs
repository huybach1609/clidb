//! Command storage and execution shared by both desktop frontends.
mod storage;
pub use storage::Store;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct CliCommand {
    pub id: String,
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub requires_root: bool,
    #[serde(default)]
    pub envs: HashMap<String, String>,
}

/// Stable error keys shared with the existing translation catalogs.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub message_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Present only after the corrupt file was backed up and reset successfully.
    #[serde(skip)]
    pub recovery_backup: Option<std::path::PathBuf>,
}

impl CommandError {
    pub fn new(key: &str, detail: Option<String>) -> Self {
        Self {
            message_key: key.to_owned(),
            detail,
            recovery_backup: None,
        }
    }

    fn with_detail(key: &str, error: impl std::fmt::Display) -> Self {
        Self::new(key, Some(error.to_string()))
    }
}

impl CliCommand {
    fn validate_envs(&self) -> Result<(), CommandError> {
        for key in self.envs.keys() {
            if ["PATH", "HOME", "USER", "PWD", "SHELL"].contains(&key.as_str())
                || key.is_empty()
                || key.contains(['=', '\0'])
                || key.starts_with('-')
            {
                return Err(CommandError::with_detail(
                    "errors.saveCli.restrictedEnv",
                    format!("Invalid or protected environment key: {key}"),
                ));
            }
        }
        Ok(())
    }
}

mod executor;
pub use executor::{execute, CommandEvent, CommandFinished, CommandLog};
