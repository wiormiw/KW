mod commands;
mod secret;

use commands::Kw;
use kw_core::store::Store;
use std::sync::Mutex;
use tauri::Manager;
#[cfg(desktop)]
use tauri::{AppHandle, Emitter};

/// Deleted notes keep their text this long.
const TRASH_DAYS: i64 = 30;

#[cfg(desktop)]
fn watch(app: AppHandle) {
    let server = app.clone();
    std::thread::spawn(move || {
        let path = server.state::<Kw>().opened.wait().1.clone();
        // When the systemd service runs, it has the port, and this one waits.
        if let Err(e) = kw_core::sync::serve(&path, &|| {}) {
            eprintln!("KW sync stopped: {e}");
        }
    });
    // The applet, the `kw` command and the sync service write to the same file.
    std::thread::spawn(move || {
        let mut last = None;
        loop {
            let version = app.state::<Kw>().store().data_version().ok();
            if last.is_some() && version != last {
                let _ = app.emit("changed", ());
            }
            last = version;
            std::thread::sleep(std::time::Duration::from_millis(800));
        }
    });
}

/// `--new` or `--note ID`, from the applet.
#[cfg(desktop)]
fn open_args(app: &AppHandle, args: &[String]) {
    let target = match args.iter().skip(1).map(String::as_str).collect::<Vec<_>>()[..] {
        ["--new", ..] => "new".to_owned(),
        ["--note", id, ..] => id.to_owned(),
        _ => return,
    };
    let _ = app.emit("open", target);
}

#[tauri::command]
fn start_args() -> Vec<String> {
    std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _| {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
        open_args(app, &args);
    }));
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_barcode_scanner::init());
    let result = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Kw::default())
        .setup(|app| {
            let dir = if cfg!(mobile) { app.path().app_data_dir()? } else { kw_core::store::desktop_dir() };
            let path = dir.join("kw.db");
            let mut store = Store::open(&path)?;
            let day = 24 * 60 * 60 * 1000;
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis() as i64;
            store.empty_trash(now - TRASH_DAYS * day)?;
            let _ = app.state::<Kw>().opened.set((Mutex::new(store), path));
            #[cfg(desktop)]
            watch(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            start_args,
            commands::overview,
            commands::list_notes,
            commands::get_note,
            commands::create_note,
            commands::patch_note,
            commands::set_deleted,
            commands::empty_trash,
            commands::save_label,
            commands::order_labels,
            commands::delete_label,
            commands::ask_notes,
            commands::ask_provider,
            commands::write_note,
            commands::stop_answer,
            commands::save_provider,
            commands::has_key,
            commands::export_excel,
            commands::read_excel,
            commands::apply_excel,
            commands::invite,
            commands::pair,
            commands::forget,
            commands::sync_now,
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("KW cannot start: {e}");
        std::process::exit(1);
    }
}
