use clidb_core::{execute, CliCommand, CommandError, CommandEvent, Store};
use tauri::{AppHandle, Emitter, Manager};

fn store(app: &AppHandle) -> Result<Store, CommandError> {
    app.path()
        .app_data_dir()
        .map(Store::new)
        .map_err(|e| CommandError::new("errors.saveCli.appDataDir", Some(e.to_string())))
}

#[tauri::command]
pub fn get_all_commands(app_handle: AppHandle) -> Result<Vec<CliCommand>, CommandError> {
    store(&app_handle)?.list()
}

#[tauri::command]
pub fn create_command(app_handle: AppHandle, data: CliCommand) -> Result<(), CommandError> {
    store(&app_handle)?.create(data)
}

#[tauri::command]
pub fn update_command(app_handle: AppHandle, data: CliCommand) -> Result<(), CommandError> {
    store(&app_handle)?.update(data)
}

#[tauri::command]
pub fn delete_command(app_handle: AppHandle, id: String) -> Result<(), CommandError> {
    store(&app_handle)?.delete(&id)
}

#[tauri::command]
pub fn reorder_commands(app_handle: AppHandle, ids: Vec<String>) -> Result<(), CommandError> {
    store(&app_handle)?.reorder(&ids)
}

#[tauri::command]
pub fn execute_command(app_handle: AppHandle, id: String) -> Result<(), CommandError> {
    let command = store(&app_handle)?.get(&id)?;
    execute(&command, move |event| {
        let _ = match event {
            CommandEvent::Log(log) => app_handle.emit("command-log", log),
            CommandEvent::Finished(result) => app_handle.emit("command-finished", result),
        };
    })
}
