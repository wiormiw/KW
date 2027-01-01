//! Brings two versions of the same record together. Wi-Fi sync and Excel import both end here.

use crate::model::{Label, Note, hash};
use crate::store::{Store, get_label, get_note, label_from, note_from, put_label, put_note};
use crate::{Result, invalid};
use rusqlite::{Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// What another device has of one record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Head {
    pub id: String,
    pub rev: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    New,
    Same,
    /// The incoming version is one that this device already replaced.
    Older,
    Newer,
    /// Both changed, but not the same field.
    Merge,
    /// Both changed the title or the text.
    Conflict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Mine,
    Theirs,
    /// The later one keeps the note. The other one becomes a new note.
    Both,
}

/// Its id comes from the version, so two devices that merge separately make the same copy.
pub(crate) fn copy_of(n: &Note) -> Note {
    let h = hash(&["copy", &n.id, &n.rev]);
    let id = format!("{}-{}-7{}-8{}-{}", &h[..8], &h[8..12], &h[12..15], &h[15..18], &hash(&[&h])[..12]);
    let mut c = Note { id, parents: vec![], deleted: false, pinned: false, ..n.clone() };
    let name: String = if n.title.is_empty() { "Untitled".into() } else { n.title.chars().take(480).collect() };
    c.title = format!("{name} (other version)");
    c.rev = hash(&["", &c.content()]);
    c
}

/// Compares only the history, not the content.
fn relation(rev: &str, parents: &[String], in_rev: &str, in_parents: &[String]) -> Outcome {
    if rev == in_rev {
        Outcome::Same
    } else if in_parents.iter().any(|p| p == rev) {
        Outcome::Newer
    } else if parents.iter().any(|p| p == in_rev) {
        Outcome::Older
    } else {
        Outcome::Conflict
    }
}

/// The history of the merged record. The order does not depend on which device merges.
fn join(a: (&str, &[String]), b: (&str, &[String])) -> Vec<String> {
    let (a, b) = if a.0 > b.0 { (a, b) } else { (b, a) };
    let mut all = vec![a.0.to_owned(), b.0.to_owned()];
    for i in 0..a.1.len().max(b.1.len()) {
        for p in [a.1.get(i), b.1.get(i)].into_iter().flatten() {
            if !all.contains(p) {
                all.push(p.clone());
            }
        }
    }
    all
}

fn pick<T: Clone + PartialEq>(base: Option<&T>, win: &T, lose: &T) -> T {
    // The winner did not touch this field, so the change of the other one stays.
    if base.is_some_and(|b| b == win) { lose.clone() } else { win.clone() }
}

struct Joined {
    note: Note,
    copy: Option<Note>,
}

fn join_notes(mine: &Note, theirs: &Note, base: Option<&Note>, choice: Choice) -> Joined {
    let mine_wins = match choice {
        Choice::Mine => true,
        Choice::Theirs => false,
        Choice::Both => (!mine.deleted, mine.updated_at, &mine.rev) > (!theirs.deleted, theirs.updated_at, &theirs.rev),
    };
    let (win, lose) = if mine_wins { (mine, theirs) } else { (theirs, mine) };
    let base = base.filter(|_| choice == Choice::Both);
    let mut n = win.clone();
    n.title = pick(base.map(|b| &b.title), &win.title, &lose.title);
    // The text and its format are one thing.
    let text = |n: &Note| (n.body.clone(), n.rich.clone());
    (n.body, n.rich) = pick(base.map(text).as_ref(), &text(win), &text(lose));
    n.label_id = pick(base.map(|b| &b.label_id), &win.label_id, &lose.label_id);
    n.due = pick(base.map(|b| &b.due), &win.due, &lose.due);
    n.done = pick(base.map(|b| &b.done), &win.done, &lose.done);
    n.pinned = pick(base.map(|b| &b.pinned), &win.pinned, &lose.pinned);
    n.created_at = mine.created_at.min(theirs.created_at);
    n.updated_at = mine.updated_at.max(theirs.updated_at);
    n.parents = join((&mine.rev, &mine.parents), (&theirs.rev, &theirs.parents));
    n.rev = hash(&[&n.parents[0], &n.parents[1], &n.content()]);
    let lost = |f: fn(&Note) -> [&str; 2]| f(&n) != f(lose) && base.is_none_or(|b| f(b) != f(lose));
    let copy = (choice == Choice::Both && !lose.deleted && (lost(|n| [&n.title, ""]) || lost(|n| [&n.body, &n.rich]))).then(|| copy_of(lose));
    Joined { note: n, copy }
}

/// The version that both sides know, if this device still has it.
fn base_for(db: &Connection, theirs: &Note) -> Result<Option<Note>> {
    let base: Option<String> = db.query_row("SELECT base FROM notes WHERE id=?1", [&theirs.id], |r| r.get(0))?;
    Ok(base.and_then(|b| serde_json::from_str::<Note>(&b).ok()).filter(|b| theirs.parents.contains(&b.rev)))
}

fn outcome(db: &Connection, theirs: &Note) -> Result<Outcome> {
    let Some(mine) = get_note(db, &theirs.id)? else { return Ok(Outcome::New) };
    Ok(match relation(&mine.rev, &mine.parents, &theirs.rev, &theirs.parents) {
        Outcome::Conflict if join_notes(&mine, theirs, base_for(db, theirs)?.as_ref(), Choice::Both).copy.is_none() => Outcome::Merge,
        o => o,
    })
}

pub(crate) fn merge_note(db: &Connection, mut theirs: Note, choice: Choice) -> Result<Outcome> {
    theirs.clean()?;
    let what = outcome(db, &theirs)?;
    match what {
        Outcome::Same | Outcome::Older => {}
        Outcome::New | Outcome::Newer => put_note(db, &theirs, true, None)?,
        Outcome::Merge | Outcome::Conflict => {
            let Some(mine) = get_note(db, &theirs.id)? else { return invalid("A note went away during the merge.") };
            let choice = if what == Outcome::Merge { Choice::Both } else { choice };
            let joined = join_notes(&mine, &theirs, base_for(db, &theirs)?.as_ref(), choice);
            put_note(db, &joined.note, true, None)?;
            if let Some(copy) = joined.copy
                && get_note(db, &copy.id)?.is_none()
            {
                put_note(db, &copy, true, None)?;
            }
        }
    }
    Ok(what)
}

pub(crate) fn merge_label(db: &Connection, mut theirs: Label) -> Result<Outcome> {
    theirs.clean()?;
    let Some(mine) = get_label(db, &theirs.id)? else {
        put_label(db, &theirs, true)?;
        return Ok(Outcome::New);
    };
    let what = relation(&mine.rev, &mine.parents, &theirs.rev, &theirs.parents);
    match what {
        Outcome::Newer => put_label(db, &theirs, true)?,
        Outcome::Conflict => {
            let mine_wins = (!mine.deleted, mine.updated_at, &mine.rev) > (!theirs.deleted, theirs.updated_at, &theirs.rev);
            let mut l = if mine_wins { mine.clone() } else { theirs.clone() };
            l.updated_at = mine.updated_at.max(theirs.updated_at);
            l.parents = join((&mine.rev, &mine.parents), (&theirs.rev, &theirs.parents));
            l.rev = hash(&[&l.parents[0], &l.parents[1], &l.content()]);
            put_label(db, &l, true)?;
        }
        _ => {}
    }
    Ok(what)
}

impl Store {
    pub fn heads(&self) -> Result<(Vec<Head>, Vec<Head>)> {
        let read = |sql: &str| -> Result<Vec<Head>> {
            let mut q = self.db.prepare(sql)?;
            Ok(q.query_map([], |r| Ok(Head { id: r.get(0)?, rev: r.get(1)? }))?.collect::<rusqlite::Result<_>>()?)
        };
        Ok((read("SELECT id, rev FROM labels")?, read("SELECT id, rev FROM notes")?))
    }

    /// The records that differ from what the other side has. From now on they count as shared,
    /// in the same transaction, so a save in between cannot replace a version that was sent.
    pub fn share(&mut self, labels: &[Head], notes: &[Head]) -> Result<(Vec<Label>, Vec<Note>)> {
        let known = |heads: &[Head]| -> HashMap<String, String> { heads.iter().map(|h| (h.id.clone(), h.rev.clone())).collect() };
        let (has_labels, has_notes) = (known(labels), known(notes));
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut out = (vec![], vec![]);
        for l in tx.prepare("SELECT * FROM labels")?.query_map([], label_from)? {
            let l = l?;
            if has_labels.get(&l.id) != Some(&l.rev) {
                tx.prepare_cached("UPDATE labels SET shared=1 WHERE id=?1")?.execute([&l.id])?;
                out.0.push(l);
            }
        }
        for n in tx.prepare("SELECT * FROM notes")?.query_map([], note_from)? {
            let n = n?;
            if has_notes.get(&n.id) != Some(&n.rev) {
                tx.prepare_cached("UPDATE notes SET shared=1 WHERE id=?1")?.execute([&n.id])?;
                out.1.push(n);
            }
        }
        tx.commit()?;
        Ok(out)
    }

    /// All or nothing. Returns how many records changed here.
    pub fn merge(&mut self, labels: Vec<Label>, notes: Vec<Note>) -> Result<usize> {
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut changed = 0;
        for l in labels {
            changed += usize::from(!matches!(merge_label(&tx, l)?, Outcome::Same | Outcome::Older));
        }
        for n in notes {
            changed += usize::from(!matches!(merge_note(&tx, n, Choice::Both)?, Outcome::Same | Outcome::Older));
        }
        tx.commit()?;
        Ok(changed)
    }

    pub fn outcome(&self, incoming: &Note) -> Result<Outcome> {
        outcome(&self.db, incoming)
    }

    pub fn merge_note(&mut self, incoming: Note, choice: Choice) -> Result<Outcome> {
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let what = merge_note(&tx, incoming, choice)?;
        tx.commit()?;
        Ok(what)
    }
}
