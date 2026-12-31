use clidb_core::{CliCommand, Store};
use std::fs;
use tempfile::tempdir;

fn command(id: &str) -> CliCommand {
    CliCommand {
        id: id.into(),
        name: "Kiểm thử".into(),
        command: "echo hello".into(),
        requires_root: true,
        envs: [("LANG".into(), "vi_VN.UTF-8".into())].into(),
    }
}

#[test]
fn legacy_crud_and_order_survive_reopening() {
    let dir = tempdir().unwrap();
    let store = Store::new(dir.path());
    assert!(store.list().unwrap().is_empty());
    let db = dir.path().join("clidb/data.json");
    fs::create_dir(db.parent().unwrap()).unwrap();
    fs::write(&db, r#"[{"id":"a","name":"old","command":"true"}]"#).unwrap();
    let old = store.get("a").unwrap();
    assert!(!old.requires_root);
    assert!(old.envs.is_empty());
    store.create(command("b")).unwrap();
    store.create(command("c")).unwrap();
    store.update(command("a")).unwrap();
    store
        .reorder(&["c".into(), "unknown".into(), "c".into()])
        .unwrap();
    assert_eq!(
        Store::new(dir.path()).list().unwrap(),
        [command("c"), command("a"), command("b")]
    );
    store.delete("a").unwrap();
    assert_eq!(
        Store::new(dir.path()).list().unwrap(),
        [command("c"), command("b")]
    );
    let error = store.update(command("a")).unwrap_err();
    assert_eq!(
        serde_json::to_value(error).unwrap(),
        serde_json::json!({"messageKey":"errors.saveCli.commandNotFound"})
    );
}

#[test]
fn preview_never_repairs_and_recovery_preserves_previous_backup() {
    let dir = tempdir().unwrap();
    let store = Store::new(dir.path());
    store.create(command("a")).unwrap();
    let db = dir.path().join("clidb/data.json");
    for invalid in ["bad", "other"] {
        fs::write(&db, invalid).unwrap();
        assert!(store.snapshot().is_err());
        assert_eq!(fs::read_to_string(&db).unwrap(), invalid);
        assert_eq!(
            store.list().unwrap_err().message_key,
            "errors.saveCli.deserialize"
        );
        assert!(store.list().unwrap().is_empty());
        assert_eq!(
            fs::read_to_string(db.with_extension("corrupt.json")).unwrap(),
            "bad"
        );
        assert!(fs::read_dir(db.parent().unwrap())
            .unwrap()
            .any(|p| fs::read_to_string(p.unwrap().path()).unwrap() == invalid));
    }
}

#[test]
fn protected_environment_does_not_overwrite_storage() {
    let dir = tempdir().unwrap();
    let store = Store::new(dir.path());
    store.create(command("a")).unwrap();
    let mut bad = command("a");
    bad.envs.insert("PATH".into(), "bad".into());
    assert!(store.create(bad.clone()).is_err());
    assert!(store.update(bad).is_err());
    assert_eq!(store.list().unwrap(), [command("a")]);
}

#[cfg(unix)]
#[test]
fn writes_preserve_relative_symlink_and_update_target() {
    let dir = tempdir().unwrap();
    let store = Store::new(dir.path());
    let db = dir.path().join("clidb/data.json");
    fs::create_dir(db.parent().unwrap()).unwrap();
    let target = dir.path().join("commands.json");
    fs::write(&target, "[]").unwrap();
    std::os::unix::fs::symlink("../commands.json", &db).unwrap();
    store.create(command("linked")).unwrap();
    assert!(db.is_symlink());
    assert_eq!(
        serde_json::from_slice::<Vec<CliCommand>>(&fs::read(target).unwrap()).unwrap(),
        [command("linked")]
    );
}
