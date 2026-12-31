//! The shell owns the modal. Discard its draft on cancel or after a successful save.
use clidb_core::CliCommand;
use std::collections::HashMap;

#[derive(Default, Clone)]
pub struct EnvRow {
    pub key: String,
    pub value: String,
}

#[derive(Clone)]
pub struct CommandDraft {
    id: String,
    pub name: String,
    pub command: String,
    pub requires_root: bool,
    pub envs: Vec<EnvRow>,
}

/// Environment row numbers are one-based.
#[derive(Debug, PartialEq, Eq)]
pub enum FormError {
    MissingId,
    NameRequired,
    CommandRequired,
    InvalidKey { row: usize },
    RestrictedKey { row: usize },
}

impl CommandDraft {
    /// Supply a fresh ID once, so retries keep the same identity.
    pub fn create(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: String::new(),
            command: String::new(),
            requires_root: false,
            envs: Vec::new(),
        }
    }

    pub fn edit(source: &CliCommand) -> Self {
        let mut envs: Vec<_> = source
            .envs
            .iter()
            .map(|(key, value)| EnvRow {
                key: key.clone(),
                value: value.clone(),
            })
            .collect();
        envs.sort_by(|a, b| a.key.cmp(&b.key));
        Self {
            id: source.id.clone(),
            name: source.name.clone(),
            command: source.command.clone(),
            requires_root: source.requires_root,
            envs,
        }
    }

    pub(super) fn errors(&self) -> Vec<FormError> {
        let mut errors = Vec::new();
        if self.id.trim().is_empty() {
            errors.push(FormError::MissingId);
        }
        if self.name.trim().is_empty() {
            errors.push(FormError::NameRequired);
        }
        if self.command.trim().is_empty() {
            errors.push(FormError::CommandRequired);
        }
        for (index, entry) in self.envs.iter().enumerate() {
            let row = index + 1;
            let key = entry.key.trim();
            if key.is_empty() && entry.value.is_empty() {
                continue;
            }
            if key.is_empty()
                || key.starts_with(|c: char| c.is_ascii_digit())
                || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                errors.push(FormError::InvalidKey { row });
            } else if matches!(key, "PATH" | "HOME" | "USER" | "PWD" | "SHELL") {
                errors.push(FormError::RestrictedKey { row });
            }
        }
        errors
    }

    pub fn to_command(&self) -> Result<CliCommand, FormError> {
        if let Some(error) = self.errors().into_iter().next() {
            return Err(error);
        }
        // As in CommandFormModal, the last occurrence wins.
        let mut envs = HashMap::new();
        for entry in &self.envs {
            let key = entry.key.trim();
            if !key.is_empty() {
                envs.insert(key.to_owned(), entry.value.clone());
            }
        }
        Ok(CliCommand {
            id: self.id.clone(),
            name: self.name.clone(),
            command: self.command.clone(),
            requires_root: self.requires_root,
            envs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> CommandDraft {
        let mut draft = CommandDraft::create("new");
        draft.name = "Ví dụ".into();
        draft.command = " echo ok ".into();
        draft.envs.push(EnvRow {
            key: "_X1".into(),
            value: "one".into(),
        });
        draft
    }

    #[test]
    fn create_checks_required_fields() {
        let mut d = CommandDraft::create("new");
        d.name = "  ".into();
        assert_eq!(d.to_command().unwrap_err(), FormError::NameRequired);
        d.name = "test".into();
        d.command = "\n".into();
        assert_eq!(d.to_command().unwrap_err(), FormError::CommandRequired);
        assert_eq!(
            CommandDraft::create("").to_command().unwrap_err(),
            FormError::MissingId
        );
    }

    #[test]
    fn edit_and_cancel_leave_original_intact() {
        let original = draft().to_command().unwrap();
        assert!(!original.requires_root);
        let mut edit = CommandDraft::edit(&original);
        edit.requires_root = true;
        edit.envs[0].value.clear();
        let saved = edit.to_command().unwrap();
        assert_eq!(saved.id, "new");
        assert!(saved.requires_root);
        assert_eq!(saved.envs["_X1"], "");
        let mut cancelled = CommandDraft::edit(&saved);
        cancelled.envs.clear();
        cancelled.name.clear();
        drop(cancelled);
        assert_eq!(CommandDraft::edit(&saved).to_command().unwrap(), saved);
        assert_eq!(saved.name, "Ví dụ");
        assert_eq!(original.envs["_X1"], "one");
    }

    #[test]
    fn duplicate_uses_last_value_and_skips_blank_rows() {
        let mut d = draft();
        d.envs.push(EnvRow::default());
        d.envs.push(EnvRow {
            key: " _X1 ".into(),
            value: " a=b".into(),
        });
        let result = d.to_command().unwrap();
        assert_eq!(result.command, " echo ok ");
        assert_eq!(result.envs.len(), 1);
        assert_eq!(result.envs["_X1"], " a=b");
    }

    #[test]
    fn reports_invalid_and_protected_rows() {
        let mut d = draft();
        for key in ["", "2BAD", "a-b", "A=B", "é", "-x", "A\0"] {
            d.envs[0].key = key.into();
            assert_eq!(
                d.to_command().unwrap_err(),
                FormError::InvalidKey { row: 1 }
            );
        }
        d.envs.insert(0, EnvRow::default());
        for key in [" PATH ", "HOME", "USER", "PWD", "SHELL"] {
            d.envs[1].key = key.into();
            assert_eq!(
                d.to_command().unwrap_err(),
                FormError::RestrictedKey { row: 2 }
            );
        }
    }
}
