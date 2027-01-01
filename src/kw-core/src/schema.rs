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
", "ALTER TABLE notes ADD COLUMN rich TEXT NOT NULL DEFAULT '';
ALTER TABLE labels ADD COLUMN words TEXT NOT NULL DEFAULT '';
-- What grew on which day: '' when something was written, or the id of a note that was finished.
-- Rows are only added, so two devices join theirs without a merge.
CREATE TABLE days(day TEXT NOT NULL, note TEXT NOT NULL, PRIMARY KEY(day, note)) STRICT, WITHOUT ROWID;
INSERT OR IGNORE INTO days SELECT date(created_at/1000,'unixepoch','localtime'), '' FROM notes WHERE title<>'' OR body<>'';
INSERT OR IGNORE INTO days SELECT date(updated_at/1000,'unixepoch','localtime'), id FROM notes WHERE done=1;
"];

/// For new and for old databases, without a new revision: then a new phone and an updated PC have the same labels.
/// It also brings back a label that was deleted when that was still possible, if no other one has its name now.
const BUILT_IN_WORDS: &str = "
UPDATE labels SET words='knowledge, pengetahuan, ilmu' WHERE id='00000000-0000-7000-8000-000000000001';
UPDATE labels SET words='recehan, receh' WHERE id='00000000-0000-7000-8000-000000000002';
UPDATE labels SET words='task, todo, tugas, pekerjaan' WHERE id='00000000-0000-7000-8000-000000000003';
UPDATE labels SET words='goal, tujuan, target, resolution, resolusi' WHERE id='00000000-0000-7000-8000-000000000004';
UPDATE labels SET deleted=0 WHERE deleted=1 AND id LIKE '00000000-0000-7000-8000-%' AND lower(name) NOT IN (SELECT lower(name) FROM labels WHERE deleted=0);
";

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
    if version < 2 {
        tx.execute_batch(BUILT_IN_WORDS)?;
    }
    tx.pragma_update(None, "user_version", STEPS.len() as i64)?;
    tx.commit()?;
    Ok(())
}
