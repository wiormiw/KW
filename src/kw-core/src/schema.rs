use crate::{Result, invalid};
use rusqlite::Connection;

/// One entry for each version. Add a new one at the end; never change an old one.
const STEPS: &[&str] = &["
CREATE TABLE labels(
  id TEXT PRIMARY KEY, name TEXT NOT NULL, description TEXT NOT NULL, color TEXT NOT NULL,
  checkable INTEGER NOT NULL, position INTEGER NOT NULL, deleted INTEGER NOT NULL, updated_at INTEGER NOT NULL,
  rev TEXT NOT NULL, parents TEXT NOT NULL, shared INTEGER NOT NULL
) STRICT;
-- n is a real key: without it VACUUM may give the rows new numbers, and the search index would point to the wrong notes.
-- base is the content of the version that other devices have, while this one has changes. The three-way merge needs it.
CREATE TABLE notes(
  n INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE, title TEXT NOT NULL, body TEXT NOT NULL, label_id TEXT, due TEXT,
  done INTEGER NOT NULL, pinned INTEGER NOT NULL, deleted INTEGER NOT NULL, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL,
  rev TEXT NOT NULL, parents TEXT NOT NULL, shared INTEGER NOT NULL, base TEXT
) STRICT;
CREATE INDEX notes_order ON notes(deleted, pinned DESC, updated_at DESC);
CREATE INDEX notes_label ON notes(label_id, deleted);
CREATE VIRTUAL TABLE notes_fts USING fts5(title, body, content='notes', content_rowid='n', tokenize='unicode61 remove_diacritics 2', prefix='2 3');
CREATE TRIGGER notes_ai AFTER INSERT ON notes BEGIN
  INSERT INTO notes_fts(rowid, title, body) VALUES (new.n, new.title, new.body);
END;
CREATE TRIGGER notes_ad AFTER DELETE ON notes BEGIN
  INSERT INTO notes_fts(notes_fts, rowid, title, body) VALUES ('delete', old.n, old.title, old.body);
END;
CREATE TRIGGER notes_au AFTER UPDATE OF title, body ON notes BEGIN
  INSERT INTO notes_fts(notes_fts, rowid, title, body) VALUES ('delete', old.n, old.title, old.body);
  INSERT INTO notes_fts(rowid, title, body) VALUES (new.n, new.title, new.body);
END;
-- Settings belong to this device. They are never synced or exported.
CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
"];

pub fn prepare(db: &mut Connection) -> Result<()> {
    db.pragma_update(None, "journal_mode", "WAL")?;
    // A saved note is on the disk, also after a power cut. It costs a few ms for each save.
    db.pragma_update(None, "synchronous", "FULL")?;
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    // IMMEDIATE: the app and the sync service can start at the same moment, and only one may create the tables.
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let version: usize = tx.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))?.try_into().unwrap_or(usize::MAX);
    if version > STEPS.len() {
        return invalid("These notes were saved by a newer version of KW. Update KW on this device to open them.");
    }
    for step in &STEPS[version..] {
        tx.execute_batch(step)?;
    }
    if version == 0 {
        crate::store::seed(&tx)?;
    }
    tx.pragma_update(None, "user_version", STEPS.len() as i64)?;
    tx.commit()?;
    Ok(())
}
