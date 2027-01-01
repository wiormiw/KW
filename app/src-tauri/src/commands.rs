use crate::secret;
use kw_core::ask::{self, Answer};
use kw_core::excel::{self, Import, Plan};
use kw_core::llm::{self, Provider};
use kw_core::merge::Choice;
use kw_core::store::{Count, Filter, Garden, NoteDraft, NoteRow, Patch, Store};
use kw_core::sync::{self, Peer, Report};
use kw_core::{Error, Label, Note};
use serde::Serialize;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::{DialogExt, FilePath};
use tauri_plugin_fs::{FsExt, OpenOptions};

#[derive(Default)]
pub struct Kw {
    /// The notes and their file. The page loads while the database opens, so its first question may come too early and waits.
    pub opened: OnceLock<(Mutex<Store>, PathBuf)>,
    pub import: Mutex<Option<Import>>,
    /// The number of the newest question. An older answer stops when it changes.
    pub question: AtomicU64,
    /// Two syncs at the same time would only do the same work twice.
    pub syncing: Mutex<()>,
}

/// The screen shows this text as it is.
type Out<T> = Result<T, String>;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Kw {
    /// A panic in one command must not block all the others. SQLite rolled its transaction back.
    pub fn store(&self) -> MutexGuard<'_, Store> {
        self.opened.wait().0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Serialize)]
pub struct Overview {
    labels: Vec<Label>,
    counts: Vec<Count>,
    provider: Option<Provider>,
    peers: Vec<PeerRow>,
    garden: Garden,
    phone: bool,
}

/// Without the key: the screen has no use for it.
#[derive(Serialize)]
pub struct PeerRow {
    id: String,
    name: String,
    last_sync: Option<i64>,
    /// This device connects to it.
    target: bool,
}

fn provider(store: &Store) -> Out<Option<Provider>> {
    Ok(store.setting("provider").map_err(text)?.and_then(|p| serde_json::from_str(&p).ok()))
}

#[tauri::command(async)]
pub fn overview(kw: State<Kw>, today: &str) -> Out<Overview> {
    let s = kw.store();
    let row = |p: Peer| PeerRow { id: p.id, name: p.name, last_sync: p.last_sync, target: !p.hosts.is_empty() };
    Ok(Overview {
        labels: s.labels().map_err(text)?,
        counts: s.counts().map_err(text)?,
        provider: provider(&s)?,
        peers: sync::peers(&s).map_err(text)?.into_iter().map(row).collect(),
        garden: s.garden(today).map_err(text)?,
        phone: cfg!(mobile),
    })
}

#[tauri::command(async)]
pub fn list_notes(kw: State<Kw>, filter: Filter) -> Out<Vec<NoteRow>> {
    kw.store().list(&filter).map_err(text)
}

#[tauri::command(async)]
pub fn get_note(kw: State<Kw>, id: &str) -> Out<Option<Note>> {
    kw.store().note(id).map_err(text)
}

#[tauri::command(async)]
pub fn create_note(kw: State<Kw>, draft: NoteDraft) -> Out<Note> {
    kw.store().create_note(draft).map_err(text)
}

#[tauri::command(async)]
pub fn patch_note(kw: State<Kw>, id: &str, patch: Patch) -> Out<Note> {
    kw.store().patch_note(id, patch).map_err(text)
}

#[tauri::command(async)]
pub fn set_deleted(kw: State<Kw>, id: &str, deleted: bool) -> Out<Note> {
    kw.store().set_deleted(id, deleted).map_err(text)
}

#[tauri::command(async)]
pub fn empty_trash(kw: State<Kw>) -> Out<()> {
    kw.store().empty_trash(i64::MAX).map_err(text)
}

#[tauri::command(async)]
pub fn save_label(kw: State<Kw>, id: Option<&str>, name: &str, description: &str, words: &str, color: &str, checkable: bool) -> Out<Label> {
    kw.store().save_label(id, name, description, words, color, checkable).map_err(text)
}

#[tauri::command(async)]
pub fn order_labels(kw: State<Kw>, ids: Vec<String>) -> Out<()> {
    kw.store().order_labels(&ids).map_err(text)
}

#[tauri::command(async)]
pub fn delete_label(kw: State<Kw>, id: &str, move_to: Option<&str>) -> Out<()> {
    kw.store().delete_label(id, move_to).map_err(text)
}

// ---- Ask

#[tauri::command(async)]
pub fn ask_notes(kw: State<Kw>, question: &str, today: &str) -> Out<Answer> {
    kw.question.fetch_add(1, Ordering::SeqCst);
    ask::find(&kw.store(), question, today).map_err(text)
}

/// Sends the notes that were found to the provider. Returns how many of them fit into the question.
#[tauri::command]
pub async fn ask_provider(app: AppHandle, question: String, today: String, on_text: Channel<String>) -> Out<usize> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        let kw = app.state::<Kw>();
        let mine = kw.question.fetch_add(1, Ordering::SeqCst) + 1;
        let (provider, notes, used) = {
            let s = kw.store();
            let p = provider(&s)?.ok_or("Add an AI provider in Settings first.")?;
            let found = ask::find(&s, &question, &today).map_err(text)?;
            let (notes, used) = ask::context(&found.notes, &s.labels().map_err(text)?, 40_000);
            (p, notes, used)
        };
        let key = secret::get();
        llm::ask(&provider, key.as_deref(), &question, &notes, &today, &mut |t| kw.question.load(Ordering::SeqCst) == mine && on_text.send(t.to_owned()).is_ok()).map_err(text)?;
        Ok(used)
    })
    .await
    .map_err(text)?
}

/// Returns false when the provider stopped before the end of the note.
#[tauri::command]
pub async fn write_note(app: AppHandle, request: String, today: String, on_text: Channel<String>) -> Out<bool> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        let kw = app.state::<Kw>();
        let mine = kw.question.fetch_add(1, Ordering::SeqCst) + 1;
        let (provider, labels) = {
            let s = kw.store();
            (provider(&s)?.ok_or("Add an AI provider in Settings first.")?, s.labels().map_err(text)?)
        };
        let key = secret::get();
        llm::write_note(&provider, key.as_deref(), &request, &labels, &today, &mut |t| kw.question.load(Ordering::SeqCst) == mine && on_text.send(t.to_owned()).is_ok()).map_err(text)
    })
    .await
    .map_err(text)?
}

#[tauri::command]
pub fn stop_answer(kw: State<Kw>) {
    kw.question.fetch_add(1, Ordering::SeqCst);
}

/// An empty address removes the provider and its key. `key: None` keeps the key that is there.
/// Returns false when the key is only kept until KW closes.
#[tauri::command(async)]
pub fn save_provider(kw: State<Kw>, url: &str, model: &str, key: Option<&str>) -> Out<bool> {
    let url = url.trim();
    if url.is_empty() {
        kw.store().set_setting("provider", None).map_err(text)?;
        secret::set("");
        return Ok(true);
    }
    llm::check_url(url).map_err(text)?;
    if model.trim().is_empty() {
        return Err("Write the name of the model too.".into());
    }
    let p = Provider { url: url.into(), model: model.trim().into() };
    let moved = provider(&kw.store())?.is_some_and(|old| old.url != p.url);
    kw.store().set_setting("provider", Some(&serde_json::to_string(&p).map_err(text)?)).map_err(text)?;
    match key {
        Some(k) => Ok(secret::set(k.trim())),
        // The old key belongs to the old address. It must not go to another company.
        None if moved => Ok(secret::set("") || secret::get().is_none()),
        None => Ok(true),
    }
}

#[tauri::command(async)]
pub fn has_key() -> bool {
    secret::get().is_some()
}

// ---- Excel

fn open(app: &AppHandle, path: FilePath, options: OpenOptions) -> Out<std::fs::File> {
    app.fs().open(path, options).map_err(|e| format!("KW cannot open this file: {e}"))
}

/// Returns false when the user closed the dialog.
#[tauri::command(async)]
pub fn export_excel(app: AppHandle, kw: State<Kw>, labels: Option<Vec<String>>, today: &str) -> Out<bool> {
    let dialog = app.dialog().file().add_filter("Excel", &["xlsx"]).set_file_name(format!("KW {today}.xlsx"));
    let Some(path) = dialog.blocking_save_file() else { return Ok(false) };
    let bytes = excel::export(&mut kw.store(), labels.as_deref()).map_err(text)?;
    #[cfg(desktop)]
    if let Ok(path) = path.clone().into_path() {
        // Write beside it, then replace: a full disk must not destroy the old export.
        let path = if path.extension().is_some() { path } else { path.with_extension("xlsx") };
        let part = path.with_extension("xlsx.part");
        let save = || -> std::io::Result<()> {
            let mut f = std::fs::File::create(&part)?;
            f.write_all(&bytes)?;
            f.sync_all()?;
            std::fs::rename(&part, &path)
        };
        return save().map(|()| true).map_err(|e| {
            let _ = std::fs::remove_file(&part);
            format!("The file was not saved: {e}")
        });
    }
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    let mut f = open(&app, path, options)?;
    f.write_all(&bytes).and_then(|()| f.flush()).map_err(|e| format!("The file was not saved: {e}"))?;
    Ok(true)
}

/// Reads a file and says what an import would do. Nothing changes yet.
#[tauri::command(async)]
pub fn read_excel(app: AppHandle, kw: State<Kw>) -> Out<Option<Plan>> {
    // Android knows the type of a file, not always its ending, so the filter would hide good files there.
    let dialog = app.dialog().file();
    let dialog = if cfg!(mobile) { dialog } else { dialog.add_filter("Excel", &["xlsx"]) };
    let Some(path) = dialog.blocking_pick_file() else { return Ok(None) };
    let mut options = OpenOptions::new();
    options.read(true);
    let mut bytes = vec![];
    open(&app, path, options)?.take(65 * 1024 * 1024).read_to_end(&mut bytes).map_err(|e| format!("KW cannot read this file: {e}"))?;
    let store = kw.store();
    let import = excel::read(&store, &bytes).map_err(text)?;
    let plan = excel::plan(&store, &import).map_err(text)?;
    *kw.import.lock().unwrap_or_else(PoisonError::into_inner) = Some(import);
    Ok(Some(plan))
}

#[tauri::command(async)]
pub fn apply_excel(kw: State<Kw>, choices: HashMap<String, Choice>, restore: bool) -> Out<()> {
    let import = kw.import.lock().unwrap_or_else(PoisonError::into_inner).take().ok_or("Choose the file again.")?;
    let mut store = kw.store();
    store.backup(&kw.opened.wait().1.with_file_name("backups")).map_err(|e| format!("KW did not import the file, because the backup failed: {e}"))?;
    excel::apply(&mut store, import, &choices, restore).map_err(text)
}

// ---- sync

#[derive(Serialize)]
pub struct Invite {
    link: String,
    svg: String,
    address: String,
}

#[tauri::command(async)]
pub fn invite(kw: State<Kw>) -> Out<Invite> {
    let hosts = sync::addresses();
    if hosts.is_empty() {
        return Err("This PC is not in a home network. Connect it to your Wi-Fi or router first.".into());
    }
    let link = sync::invite(&kw.store(), &sync::device_name(), &hosts, sync::PORT).map_err(text)?;
    let code = qrcode::QrCode::new(&link).map_err(text)?;
    // Always dark on white, also in the dark theme: many cameras cannot read it the other way.
    let svg = code.render::<qrcode::render::svg::Color>().min_dimensions(240, 240).dark_color(qrcode::render::svg::Color("#101510")).light_color(qrcode::render::svg::Color("#ffffff")).build();
    Ok(Invite { link, svg, address: format!("{}:{}", hosts[0], sync::PORT) })
}

#[tauri::command(async)]
pub fn pair(kw: State<Kw>, link: &str) -> Out<()> {
    sync::accept_invite(&kw.store(), link).map(|_| ()).map_err(text)
}

#[tauri::command(async)]
pub fn forget(kw: State<Kw>, id: &str) -> Out<()> {
    sync::forget(&kw.store(), id).map_err(text)
}

/// `None` when another sync runs already.
#[tauri::command]
pub async fn sync_now(app: AppHandle, device: String) -> Out<Option<Report>> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        let kw = app.state::<Kw>();
        let Ok(_one) = kw.syncing.try_lock() else { return Ok(None) };
        // Its own connection: the notes stay usable during a slow sync.
        let mut store = Store::open(&kw.opened.wait().1).map_err(text)?;
        let mut all = Report::default();
        for p in sync::peers(&store).map_err(text)?.iter().filter(|p| !p.hosts.is_empty()) {
            let r = sync::sync(&mut store, p, &device).map_err(|e: Error| e.to_string())?;
            all.received += r.received;
            all.sent += r.sent;
        }
        Ok(Some(all))
    })
    .await
    .map_err(text)?
}
