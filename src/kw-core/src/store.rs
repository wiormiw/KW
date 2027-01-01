use crate::model::{Label, Note, hash};
use crate::{Error, GOALS, KNOWLEDGE, Result, SLICE_OF_LIFE, TASK, invalid};
use rusqlite::{Connection, OptionalExtension, Row, named_params, params};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub struct Store {
    pub(crate) db: Connection,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct NoteDraft {
    pub title: String,
    pub body: String,
    /// If it is not empty, the body comes from it.
    pub rich: String,
    pub label_id: Option<String>,
    pub due: Option<String>,
}

/// Only the fields that are present change. For `label_id` and `due`, an empty text removes the value.
/// A body without `rich` is plain text and removes the format. `seen_title`, `seen_body` and `seen_rich` are the texts that the editor started from.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Patch {
    pub title: Option<String>,
    pub body: Option<String>,
    pub rich: Option<String>,
    pub label_id: Option<String>,
    pub due: Option<String>,
    pub done: Option<bool>,
    pub pinned: Option<bool>,
    pub seen_title: Option<String>,
    pub seen_body: Option<String>,
    pub seen_rich: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    #[default]
    Active,
    /// Not ticked, with a label that has tick boxes.
    Open,
    Trash,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Filter {
    pub view: View,
    pub label_id: Option<String>,
    pub unlabeled: bool,
    pub query: String,
    /// 0 means 100.
    pub limit: u32,
    pub offset: u32,
}

/// A note in a list: the start of the text, not all of it.
#[derive(Debug, Clone, Serialize)]
pub struct NoteRow {
    pub id: String,
    pub title: String,
    pub excerpt: String,
    pub label_id: Option<String>,
    pub due: Option<String>,
    pub done: bool,
    pub pinned: bool,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Count {
    pub label_id: Option<String>,
    pub total: i64,
    pub open: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Day {
    pub day: String,
    pub wrote: bool,
    /// Notes that were finished on this day.
    pub flowers: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Garden {
    /// Seven days. The last one is today.
    pub week: Vec<Day>,
    /// Days in a row with something written or finished. Today may still be empty.
    pub streak: u32,
    pub total: u32,
}

/// Where the desktop app, the `kw` command and the sync service keep the notes. `KW_DATA` changes it, for tests.
pub fn desktop_dir() -> PathBuf {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("KW_DATA").or_else(|| var("XDG_DATA_HOME").map(|d| d.join("kw"))).unwrap_or_else(|| var("HOME").unwrap_or_default().join(".local/share/kw"))
}

pub(crate) fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

pub(crate) fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

fn list_of(json: String) -> Vec<String> {
    serde_json::from_str(&json).unwrap_or_default()
}

fn json(list: &[String]) -> String {
    serde_json::to_string(list).unwrap_or_else(|_| "[]".into())
}

pub(crate) fn note_from(r: &Row) -> rusqlite::Result<Note> {
    Ok(Note {
        id: r.get("id")?,
        title: r.get("title")?,
        body: r.get("body")?,
        rich: r.get("rich")?,
        label_id: r.get("label_id")?,
        due: r.get("due")?,
        done: r.get("done")?,
        pinned: r.get("pinned")?,
        deleted: r.get("deleted")?,
        created_at: r.get("created_at")?,
        updated_at: r.get("updated_at")?,
        rev: r.get("rev")?,
        parents: list_of(r.get("parents")?),
    })
}

pub(crate) fn label_from(r: &Row) -> rusqlite::Result<Label> {
    Ok(Label {
        id: r.get("id")?,
        name: r.get("name")?,
        description: r.get("description")?,
        words: r.get("words")?,
        color: r.get("color")?,
        checkable: r.get("checkable")?,
        position: r.get("position")?,
        deleted: r.get("deleted")?,
        updated_at: r.get("updated_at")?,
        rev: r.get("rev")?,
        parents: list_of(r.get("parents")?),
    })
}

pub(crate) fn put_label(db: &Connection, l: &Label, shared: bool) -> Result<()> {
    db.prepare_cached(
        "INSERT INTO labels(id,name,description,words,color,checkable,position,deleted,updated_at,rev,parents,shared)
         VALUES (:id,:name,:description,:words,:color,:checkable,:position,:deleted,:updated_at,:rev,:parents,:shared)
         ON CONFLICT(id) DO UPDATE SET name=:name,description=:description,words=:words,color=:color,checkable=:checkable,position=:position,
           deleted=:deleted,updated_at=:updated_at,rev=:rev,parents=:parents,shared=:shared",
    )?
    .execute(named_params! {
        ":id": l.id, ":name": l.name, ":description": l.description, ":words": l.words, ":color": l.color, ":checkable": l.checkable, ":position": l.position,
        ":deleted": l.deleted, ":updated_at": l.updated_at, ":rev": l.rev, ":parents": json(&l.parents), ":shared": shared,
    })?;
    Ok(())
}

pub(crate) fn put_note(db: &Connection, n: &Note, shared: bool, base: Option<&Note>) -> Result<()> {
    let base = base.map(|b| serde_json::to_string(b).map_err(|e| Error::Invalid(e.to_string()))).transpose()?;
    db.prepare_cached(
        "INSERT INTO notes(id,title,body,rich,label_id,due,done,pinned,deleted,created_at,updated_at,rev,parents,shared,base)
         VALUES (:id,:title,:body,:rich,:label_id,:due,:done,:pinned,:deleted,:created_at,:updated_at,:rev,:parents,:shared,:base)
         ON CONFLICT(id) DO UPDATE SET title=:title,body=:body,rich=:rich,label_id=:label_id,due=:due,done=:done,pinned=:pinned,deleted=:deleted,
           created_at=:created_at,updated_at=:updated_at,rev=:rev,parents=:parents,shared=:shared,base=:base",
    )?
    .execute(named_params! {
        ":id": n.id, ":title": n.title, ":body": n.body, ":rich": n.rich, ":label_id": n.label_id, ":due": n.due, ":done": n.done, ":pinned": n.pinned,
        ":deleted": n.deleted, ":created_at": n.created_at, ":updated_at": n.updated_at, ":rev": n.rev, ":parents": json(&n.parents),
        ":shared": shared, ":base": base,
    })?;
    Ok(())
}

pub(crate) fn get_note(db: &Connection, id: &str) -> Result<Option<Note>> {
    Ok(db.prepare_cached("SELECT * FROM notes WHERE id=?1")?.query_row([id], note_from).optional()?)
}

pub(crate) fn get_label(db: &Connection, id: &str) -> Result<Option<Label>> {
    Ok(db.prepare_cached("SELECT * FROM labels WHERE id=?1")?.query_row([id], label_from).optional()?)
}

pub(crate) fn seed(db: &Connection) -> Result<()> {
    let labels = [
        (KNOWLEDGE, "Knowledge", "Things worth knowing again: how-tos, facts, lessons.", "#3f8f4f", false),
        (SLICE_OF_LIFE, "Slice of Life", "Small change from everyday life. Info recehan, but yours.", "#d9668a", false),
        (TASK, "Task", "Something to do, with a tick box and a due date.", "#b98a10", true),
        (GOALS, "Goals", "Where you want to be, and by when.", "#2f8a8a", true),
    ];
    for (i, (id, name, description, color, checkable)) in labels.into_iter().enumerate() {
        let mut l = Label {
            id: id.into(),
            name: name.into(),
            description: description.into(),
            words: String::new(),
            color: color.into(),
            checkable,
            position: i as i64,
            deleted: false,
            updated_at: 0,
            rev: String::new(),
            parents: vec![],
        };
        l.rev = hash(&["", &l.content()]);
        put_label(db, &l, true)?;
    }
    Ok(())
}

/// Saves a change that the user made. A version that nobody else has seen is replaced; a shared one becomes a parent.
/// So `parents` grows with each sync, not with each automatic save.
fn change_note(db: &Connection, old: &Note, mut new: Note) -> Result<Note> {
    new.clean()?;
    if new.content() == old.content() {
        return Ok(old.clone());
    }
    let (shared, base): (bool, Option<String>) = db.query_row("SELECT shared, base FROM notes WHERE id=?1", [&old.id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let base = if shared {
        new.parents.insert(0, old.rev.clone());
        Some(old.clone())
    } else {
        base.and_then(|b| serde_json::from_str(&b).ok())
    };
    new.updated_at = now().max(old.updated_at + 1);
    new.rev = hash(&[new.parents.first().map_or("", |p| p), &new.content()]);
    new.clean()?;
    put_note(db, &new, false, base.as_ref())?;
    if new.done && !old.done {
        grow(db, &new.id)?;
    } else if !new.same_text(old) {
        grow(db, "")?;
    }
    Ok(new)
}

fn change_label(db: &Connection, old: &Label, mut new: Label) -> Result<Label> {
    new.clean()?;
    if new.content() == old.content() {
        return Ok(old.clone());
    }
    if db.query_row("SELECT shared FROM labels WHERE id=?1", [&old.id], |r| r.get(0))? {
        new.parents.insert(0, old.rev.clone());
    }
    new.updated_at = now().max(old.updated_at + 1);
    new.rev = hash(&[new.parents.first().map_or("", |p| p), &new.content()]);
    new.clean()?;
    put_label(db, &new, false)?;
    Ok(new)
}

/// A word may belong to one label only, or Ask would have to guess. `had` are the words that this label had before:
/// a clash that came from another device must not block a change of the color.
fn check_terms(db: &Connection, l: &Label, had: &[String]) -> Result<()> {
    let mut q = db.prepare_cached("SELECT * FROM labels WHERE deleted=0 AND id<>?1")?;
    for other in q.query_map([&l.id], label_from)? {
        let other = other?;
        let theirs = other.terms();
        if let Some(t) = l.terms().iter().find(|t| !had.contains(t) && theirs.contains(t)) {
            return invalid(format!("“{t}” already belongs to the label {}. A word can only have one label.", other.name));
        }
    }
    Ok(())
}

pub(crate) fn insert_note(db: &Connection, mut n: Note) -> Result<Note> {
    n.clean()?;
    if n.is_blank() {
        return invalid("Write a title or some text first.");
    }
    n.rev = hash(&["", &n.content()]);
    put_note(db, &n, false, None)?;
    grow(db, "")?;
    Ok(n)
}

fn grow(db: &Connection, note: &str) -> Result<()> {
    db.prepare_cached("INSERT OR IGNORE INTO days VALUES (date('now','localtime'), ?1)")?.execute([note])?;
    Ok(())
}

/// Each word must be the start of a word in the note. Quotes turn the operators of FTS5 into plain text.
pub(crate) fn fts_query(text: &str, join: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| format!("\"{w}\"*")).collect::<Vec<_>>().join(join)
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut db = Connection::open(path)?;
        // Notes are private: only this user may read the file. SQLite gives the WAL file the same mode.
        #[cfg(unix)]
        std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
        crate::schema::prepare(&mut db)?;
        Ok(Self { db })
    }

    pub fn memory() -> Result<Self> {
        let mut db = Connection::open_in_memory()?;
        crate::schema::prepare(&mut db)?;
        Ok(Self { db })
    }

    /// Changes when another process, for example the sync service, wrote to the file.
    pub fn data_version(&self) -> Result<i64> {
        Ok(self.db.pragma_query_value(None, "data_version", |r| r.get(0))?)
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self.db.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0)).optional()?)
    }

    pub fn set_setting(&self, key: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(v) => self.db.execute("INSERT INTO settings VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2", [key, v])?,
            None => self.db.execute("DELETE FROM settings WHERE key=?1", [key])?,
        };
        Ok(())
    }

    // ---- the garden

    /// In the time zone of this device.
    pub fn today(&self) -> Result<String> {
        Ok(self.db.query_row("SELECT date('now','localtime')", [], |r| r.get(0))?)
    }

    pub fn days(&self) -> Result<Vec<(String, String)>> {
        let mut q = self.db.prepare("SELECT day, note FROM days ORDER BY day, note")?;
        Ok(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_days(&self, rows: &[(String, String)]) -> Result<()> {
        let tx = self.db.unchecked_transaction()?;
        for (day, note) in rows {
            if crate::model::is_date(day) && (note.is_empty() || uuid::Uuid::try_parse(note).is_ok()) {
                tx.prepare_cached("INSERT OR IGNORE INTO days VALUES (?1, ?2)")?.execute([day, note])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn garden(&self, today: &str) -> Result<Garden> {
        // A note blooms once, on the first day that it was finished, and not while it is open again.
        let bloom = "SELECT MIN(day) AS day FROM days JOIN notes ON notes.id=note WHERE notes.done=1 GROUP BY note";
        let mut q = self.db.prepare(&format!(
            "WITH RECURSIVE w(i) AS (SELECT 6 UNION ALL SELECT i-1 FROM w WHERE i>0), d AS (SELECT date(?1, '-'||i||' days') AS day FROM w), b AS ({bloom})
             SELECT d.day, EXISTS(SELECT 1 FROM days WHERE days.day=d.day), (SELECT COUNT(*) FROM b WHERE b.day=d.day) FROM d ORDER BY d.day"
        ))?;
        let week = q.query_map([today], |r| Ok(Day { day: r.get(0)?, wrote: r.get(1)?, flowers: r.get(2)? }))?.collect::<rusqlite::Result<_>>()?;
        let total = self.db.query_row(&format!("SELECT COUNT(*) FROM ({bloom})"), [], |r| r.get(0))?;
        let mut q = self.db.prepare("SELECT DISTINCT CAST(julianday(?1)-julianday(day) AS INTEGER) AS back FROM days WHERE day<=?1 ORDER BY back")?;
        let back: Vec<i64> = q.query_map([today], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        let start = back.first().copied().filter(|b| *b <= 1).unwrap_or(0);
        let streak = (start..).zip(&back).take_while(|(want, is)| want == *is).count() as u32;
        Ok(Garden { week, streak, total })
    }

    // ---- labels

    pub fn labels(&self) -> Result<Vec<Label>> {
        let mut q = self.db.prepare_cached("SELECT * FROM labels WHERE deleted=0 ORDER BY position, name, id")?;
        Ok(q.query_map([], label_from)?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_label(&mut self, id: Option<&str>, name: &str, description: &str, words: &str, color: &str, checkable: bool) -> Result<Label> {
        let tx = self.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        // Compared here, not in SQL: SQLite only knows the case of ASCII letters.
        let wanted = name.trim().to_lowercase();
        let taken = {
            let mut q = tx.prepare_cached("SELECT id, name FROM labels WHERE deleted=0")?;
            let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
            rows.into_iter().any(|(other, n)| Some(other.as_str()) != id && n.to_lowercase() == wanted)
        };
        if taken {
            return invalid(format!("You already have a label called {}.", name.trim()));
        }
        let saved = match id {
            Some(id) => {
                let old = get_label(&tx, id)?.filter(|l| !l.deleted).ok_or(Error::NotFound)?;
                let new = Label { name: name.into(), description: description.into(), words: words.into(), color: color.into(), checkable, ..old.clone() };
                let new = change_label(&tx, &old, new)?;
                check_terms(&tx, &new, &old.terms())?;
                new
            }
            None => {
                let mut l = Label {
                    id: new_id(),
                    name: name.into(),
                    description: description.into(),
                    words: words.into(),
                    color: color.into(),
                    checkable,
                    position: tx.query_row("SELECT COALESCE(MAX(position),-1)+1 FROM labels WHERE deleted=0", [], |r| r.get(0))?,
                    deleted: false,
                    updated_at: now(),
                    rev: String::new(),
                    parents: vec![],
                };
                l.clean()?;
                check_terms(&tx, &l, &[])?;
                l.rev = hash(&["", &l.content()]);
                put_label(&tx, &l, false)?;
                l
            }
        };
        tx.commit()?;
        Ok(saved)
    }

    /// Labels that are not in the list come after it, in their old order.
    pub fn order_labels(&mut self, ids: &[String]) -> Result<()> {
        let mut labels = self.labels()?;
        labels.sort_by_key(|l| ids.iter().position(|i| *i == l.id).unwrap_or(usize::MAX));
        let tx = self.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for (i, l) in labels.iter().enumerate() {
            change_label(&tx, l, Label { position: i as i64, ..l.clone() })?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The notes move to another label, or stay without one. They are never deleted with the label.
    pub fn delete_label(&mut self, id: &str, move_to: Option<&str>) -> Result<()> {
        if crate::BUILT_IN.contains(&id) {
            return invalid("This label comes with KW and cannot be deleted. You can change its name, color and words.");
        }
        let tx = self.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let old = get_label(&tx, id)?.filter(|l| !l.deleted).ok_or(Error::NotFound)?;
        if let Some(to) = move_to
            && (to == id || get_label(&tx, to)?.is_none_or(|l| l.deleted))
        {
            return invalid("Choose another label for the notes.");
        }
        let notes = {
            let mut q = tx.prepare_cached("SELECT * FROM notes WHERE label_id=?1")?;
            q.query_map([id], note_from)?.collect::<rusqlite::Result<Vec<_>>>()?
        };
        for n in &notes {
            change_note(&tx, n, Note { label_id: move_to.map(Into::into), ..n.clone() })?;
        }
        change_label(&tx, &old, Label { deleted: true, ..old.clone() })?;
        tx.commit()?;
        Ok(())
    }

    // ---- notes

    pub fn note(&self, id: &str) -> Result<Option<Note>> {
        get_note(&self.db, id)
    }

    pub fn create_note(&mut self, d: NoteDraft) -> Result<Note> {
        let at = now();
        let mut n = Note {
            id: new_id(),
            title: d.title,
            body: String::new(),
            rich: String::new(),
            label_id: d.label_id.filter(|l| !l.is_empty()),
            due: d.due.filter(|l| !l.is_empty()),
            done: false,
            pinned: false,
            deleted: false,
            created_at: at,
            updated_at: at,
            rev: String::new(),
            parents: vec![],
        };
        n.set_text(d.body, d.rich)?;
        insert_note(&self.db, n)
    }

    pub fn patch_note(&mut self, id: &str, p: Patch) -> Result<Note> {
        let tx = self.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let old = get_note(&tx, id)?.ok_or(Error::NotFound)?;
        let mut new = old.clone();
        if let Some(v) = p.title {
            new.title = v;
        }
        if p.body.is_some() || p.rich.is_some() {
            new.set_text(p.body.unwrap_or_default(), p.rich.unwrap_or_default())?;
        }
        if let Some(v) = p.label_id {
            new.label_id = Some(v).filter(|v| !v.is_empty());
        }
        if let Some(v) = p.due {
            new.due = Some(v).filter(|v| !v.is_empty());
        }
        new.done = p.done.unwrap_or(new.done);
        new.pinned = p.pinned.unwrap_or(new.pinned);
        new.clean()?;
        // What the editor started from, cleaned like the stored note. Otherwise "Keys " and "Keys" look like a change from elsewhere.
        let mut seen = old.clone();
        if let Some(v) = p.seen_title {
            seen.title = v;
        }
        if let Some(v) = p.seen_body {
            seen.set_text(v, p.seen_rich.unwrap_or_default())?;
        }
        seen.clean()?;
        let text = |n: &Note| (n.body.clone(), n.rich.clone());
        if (seen.title != old.title && old.title != new.title) || (text(&seen) != text(&old) && text(&old) != text(&new)) {
            let copy = crate::merge::copy_of(&old);
            if get_note(&tx, &copy.id)?.is_none() {
                put_note(&tx, &copy, false, None)?;
            }
        }
        // Typing into a note that was deleted elsewhere brings it back.
        if old.deleted && !new.same_text(&old) {
            new.deleted = false;
        }
        let saved = change_note(&tx, &old, new)?;
        tx.commit()?;
        Ok(saved)
    }

    pub fn set_deleted(&mut self, id: &str, deleted: bool) -> Result<Note> {
        let tx = self.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let old = get_note(&tx, id)?.ok_or(Error::NotFound)?;
        let saved = change_note(&tx, &old, Note { deleted, ..old.clone() })?;
        tx.commit()?;
        Ok(saved)
    }

    /// Removes the text of notes that were deleted before `before`. The empty record stays:
    /// without it, the next sync with a device that still has the note would bring it back.
    pub fn empty_trash(&mut self, before: i64) -> Result<()> {
        self.db.execute("UPDATE notes SET title='', body='', rich='', base=NULL WHERE deleted=1 AND updated_at<?1 AND (title<>'' OR body<>'')", [before])?;
        Ok(())
    }

    pub fn list(&self, f: &Filter) -> Result<Vec<NoteRow>> {
        let words = fts_query(&f.query, " ");
        if !words.is_empty() {
            let rows = self.select(f, Some(&words), None)?;
            if !rows.is_empty() || f.offset > 0 {
                return Ok(rows);
            }
        }
        if f.query.trim().is_empty() {
            return self.select(f, None, None);
        }
        // The index only knows the start of words, and it sees a Japanese sentence as one word.
        let like = f.query.trim().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        self.select(f, None, Some(&format!("%{like}%")))
    }

    fn select(&self, f: &Filter, fts: Option<&str>, like: Option<&str>) -> Result<Vec<NoteRow>> {
        let checkable = match &f.label_id {
            Some(id) => get_label(&self.db, id)?.is_some_and(|l| l.checkable),
            None => f.view == View::Open,
        };
        let order = match (fts, checkable, f.view) {
            (Some(_), ..) => "bm25(notes_fts, 8.0, 1.0), n.updated_at DESC",
            (_, true, View::Active | View::Open) => "n.done, n.pinned DESC, n.due IS NULL, n.due, n.updated_at DESC",
            (.., View::Trash) => "n.updated_at DESC",
            _ => "n.pinned DESC, n.updated_at DESC",
        };
        let sql = format!(
            "SELECT n.id, n.title, substr(n.body,1,240) AS excerpt, l.id AS label_id, n.due, n.done, n.pinned, n.updated_at
             FROM notes n {} LEFT JOIN labels l ON l.id=n.label_id AND l.deleted=0
             WHERE n.deleted=:deleted AND (n.title<>'' OR n.body<>'')
               AND (:label IS NULL OR n.label_id=:label) AND (:unlabeled=0 OR l.id IS NULL)
               AND (:open=0 OR (n.done=0 AND l.checkable=1))
               AND (:like IS NULL OR n.title LIKE :like ESCAPE '\\' OR n.body LIKE :like ESCAPE '\\') {}
             ORDER BY {order}, n.n DESC LIMIT :limit OFFSET :offset",
            if fts.is_some() { "JOIN notes_fts ON notes_fts.rowid=n.n" } else { "" },
            if fts.is_some() { "AND notes_fts MATCH :fts" } else { "AND :fts IS NULL" },
        );
        let mut q = self.db.prepare_cached(&sql)?;
        let rows = q.query_map(
            named_params! {
                ":deleted": f.view == View::Trash, ":label": f.label_id, ":unlabeled": f.unlabeled, ":open": f.view == View::Open,
                ":like": like, ":fts": fts, ":limit": if f.limit == 0 { 100 } else { f.limit }, ":offset": f.offset,
            },
            |r| {
                Ok(NoteRow {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    excerpt: r.get(2)?,
                    label_id: r.get(3)?,
                    due: r.get(4)?,
                    done: r.get(5)?,
                    pinned: r.get(6)?,
                    updated_at: r.get(7)?,
                })
            },
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn counts(&self) -> Result<Vec<Count>> {
        let mut q = self.db.prepare_cached(
            "SELECT l.id, COUNT(*), COALESCE(SUM(n.done=0 AND l.checkable=1),0) FROM notes n LEFT JOIN labels l ON l.id=n.label_id AND l.deleted=0
             WHERE n.deleted=0 AND (n.title<>'' OR n.body<>'') GROUP BY l.id",
        )?;
        Ok(q.query_map([], |r| Ok(Count { label_id: r.get(0)?, total: r.get(1)?, open: r.get(2)? }))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Writes a complete copy of the database to `dir` and keeps the newest ten.
    pub fn backup(&self, dir: &Path) -> Result<PathBuf> {
        std::fs::create_dir_all(dir)?;
        // The id starts with the time, so the names sort by age.
        let path = dir.join(format!("kw-{}.db", new_id()));
        self.db.execute("VACUUM INTO ?1", params![path.to_string_lossy()])?;
        #[cfg(unix)]
        std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
        let mut old: Vec<_> = std::fs::read_dir(dir)?
            .filter_map(|f| f.ok().map(|f| f.path()))
            .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("kw-") && n.to_string_lossy().ends_with(".db")))
            .collect();
        old.sort();
        for p in old.iter().rev().skip(10) {
            std::fs::remove_file(p)?;
        }
        Ok(path)
    }
}
