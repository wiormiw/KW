//! One sheet for each label. Hidden columns and sheets carry the ids and the history, so a file that comes back
//! updates the notes that it came from. A sheet that was made by hand works too: it needs a Title or a Note column.

use crate::merge::{Choice, Outcome, merge_label, merge_note};
use crate::model::{Label, Note, hash, is_date};
use crate::store::{Store, get_note, label_from, note_from, now, put_note};
use crate::{Error, Result, invalid};
use calamine::{Data, Reader, Xlsx};
use rust_xlsxwriter::{ExcelDateTime, Format, FormatAlign, Workbook, Worksheet, XlsxError};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::Cursor;

/// Excel's own limit for one cell, in UTF-16 units. A longer text continues in hidden columns.
const CELL: usize = 32_767;
const MAX_FILE: usize = 64 * 1024 * 1024;
const LABELS: &str = "_kw";
const DELETED: &str = "_kw_deleted";
/// The formats, each in as many cells as it needs: the id, then the document.
const RICH: &str = "_kw_format";
const NO_LABEL: &str = "No label";
/// Names that office programs give to a sheet. They say nothing about the notes.
const PLAIN_SHEETS: [&str; 4] = ["no label", "notes", "sheet", "worksheet"];
const COLUMNS: [&str; 8] = ["Title", "Note", "Due", "Done", "Pinned", "Created", "Updated", "kw"];
const META: u16 = 7;

/// What a row was when it was exported. `content` shows if somebody changed it since.
#[derive(Serialize, Deserialize)]
struct Meta {
    id: String,
    rev: String,
    parents: Vec<String>,
    content: String,
    created_at: i64,
    updated_at: i64,
}

/// A file that was read, but not saved yet.
pub struct Import {
    labels: Vec<Label>,
    notes: Vec<Note>,
    new_labels: Vec<String>,
    problems: Vec<String>,
}

#[derive(Debug, Default, Serialize)]
pub struct Plan {
    pub new: usize,
    pub updated: usize,
    pub unchanged: usize,
    /// This device has a newer version.
    pub older: usize,
    /// In the file, but deleted here.
    pub in_trash: usize,
    pub deleted: usize,
    pub conflicts: Vec<Conflict>,
    pub new_labels: Vec<String>,
    pub problems: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Conflict {
    pub id: String,
    pub title: String,
    pub mine: String,
    pub theirs: String,
    pub mine_title: String,
    pub theirs_title: String,
}

impl From<XlsxError> for Error {
    fn from(e: XlsxError) -> Self {
        Self::Invalid(format!("The Excel file could not be written: {e}"))
    }
}

fn to_json(v: &impl Serialize) -> Result<String> {
    serde_json::to_string(v).map_err(|e| Error::Invalid(e.to_string()))
}

fn cells(text: &str) -> Vec<&str> {
    let (mut out, mut start, mut units) = (vec![], 0, 0);
    for (i, c) in text.char_indices() {
        if units + c.len_utf16() > CELL {
            out.push(&text[start..i]);
            (start, units) = (i, 0);
        }
        units += c.len_utf16();
    }
    out.push(&text[start..]);
    out
}

/// Excel refuses some characters, more than 31 of them, two equal names, and the name "History".
fn sheet_name(name: &str, used: &mut HashSet<String>) -> String {
    let clean: String = name.chars().map(|c| if "[]:*?/\\".contains(c) { '-' } else { c }).collect();
    let clean = clean.trim_matches('\'').trim();
    for i in 1.. {
        let end = if i == 1 { String::new() } else { format!(" {i}") };
        let mut units = end.encode_utf16().count();
        let short: String = clean.chars().take_while(|c| { units += c.len_utf16(); units <= 31 }).collect();
        let full = format!("{}{end}", short.trim_end().trim_end_matches('\''));
        let key = full.to_lowercase();
        if !full.is_empty() && key != "history" && !key.starts_with("_kw") && used.insert(key) {
            return full;
        }
    }
    unreachable!("the counter always finds a free name")
}

fn day(ms: i64) -> Result<ExcelDateTime> {
    Ok(ExcelDateTime::from_timestamp(ms.clamp(0, 4_102_444_800_000) / 1000)?)
}

pub fn export(store: &mut Store, only: Option<&[String]>) -> Result<Vec<u8>> {
    let tx = store.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let labels: Vec<Label> = tx.prepare("SELECT * FROM labels ORDER BY position, name, id")?.query_map([], label_from)?.collect::<rusqlite::Result<_>>()?;
    let mut notes: Vec<Note> = tx.prepare("SELECT * FROM notes ORDER BY done, due IS NULL, due, updated_at DESC, n")?.query_map([], note_from)?.collect::<rusqlite::Result<_>>()?;
    // These versions leave the device now, so the next change must build on them.
    tx.execute_batch("UPDATE notes SET shared=1; UPDATE labels SET shared=1;")?;
    tx.commit()?;

    let live: HashSet<&str> = labels.iter().filter(|l| !l.deleted).map(|l| l.id.as_str()).collect();
    for n in &mut notes {
        n.label_id = n.label_id.take().filter(|l| live.contains(l.as_str()));
    }
    let wanted = |id: Option<&str>| only.is_none_or(|o| id.is_some_and(|id| o.iter().any(|x| x == id)));

    let mut book = Workbook::new();
    let head = Format::new().set_bold().set_background_color("#DDEBC8").set_font_color("#1F3A24");
    let wrap = Format::new().set_text_wrap().set_align(FormatAlign::Top);
    let date = Format::new().set_num_format("yyyy-mm-dd").set_align(FormatAlign::Top);
    let (mut used, mut names) = (HashSet::new(), vec![]);
    let sheets = labels.iter().filter(|l| !l.deleted).map(Some).chain([None]);
    for label in sheets {
        let id = label.map(|l| l.id.as_str());
        let rows: Vec<&Note> = notes.iter().filter(|n| !n.deleted && !n.is_blank() && n.label_id.as_deref() == id).collect();
        if !wanted(id) || (label.is_none() && rows.is_empty()) {
            continue;
        }
        let name = sheet_name(label.map_or(NO_LABEL, |l| &l.name), &mut used);
        let sheet = book.add_worksheet().set_name(&name)?;
        names.push((name, id));
        for (c, title) in COLUMNS.iter().enumerate() {
            sheet.write_string_with_format(0, c as u16, *title, &head)?;
        }
        let mut last = META;
        for (r, n) in rows.iter().enumerate() {
            let r = u32::try_from(r + 1).unwrap_or(u32::MAX);
            last = last.max(write_note(sheet, r, n, &wrap, &date)?);
        }
        sheet.set_freeze_panes(1, 0)?;
        for (c, w) in [34.0, 70.0, 12.0, 8.0, 8.0, 12.0, 12.0].into_iter().enumerate() {
            sheet.set_column_width(c as u16, w)?;
        }
        if !label.is_some_and(|l| l.checkable) {
            sheet.set_column_range_hidden(2, 3)?;
        }
        sheet.set_column_range_hidden(META, last)?;
    }

    let sheet = book.add_worksheet().set_name(LABELS)?.set_hidden(true);
    for (r, l) in (0u32..).zip(labels.iter().filter(|l| wanted(Some(&l.id)))) {
        sheet.write_string(r, 0, names.iter().find(|n| n.1 == Some(l.id.as_str())).map_or("", |n| &n.0))?;
        sheet.write_string(r, 1, to_json(l)?)?;
    }
    let sheet = book.add_worksheet().set_name(DELETED)?.set_hidden(true);
    for (r, n) in notes.iter().filter(|n| n.deleted && wanted(n.label_id.as_deref())).enumerate() {
        // Without its text: who reads the file must not find what was deleted.
        let empty = Note { title: String::new(), body: String::new(), rich: String::new(), ..n.clone() };
        sheet.write_string(u32::try_from(r).unwrap_or(u32::MAX), 0, to_json(&empty)?)?;
    }
    let sheet = book.add_worksheet().set_name(RICH)?.set_hidden(true);
    for (r, n) in (0u32..).zip(notes.iter().filter(|n| !n.deleted && !n.rich.is_empty() && wanted(n.label_id.as_deref()))) {
        sheet.write_string(r, 0, &n.id)?;
        for (c, part) in (1u16..).zip(cells(&n.rich)) {
            sheet.write_string(r, c, part)?;
        }
    }
    Ok(book.save_to_buffer()?)
}

fn write_note(sheet: &mut Worksheet, r: u32, n: &Note, wrap: &Format, date: &Format) -> Result<u16> {
    let body = cells(&n.body);
    // write_string never makes a formula, so a note that starts with "=" stays text.
    sheet.write_string_with_format(r, 0, &n.title, wrap)?;
    sheet.write_string_with_format(r, 1, body[0], wrap)?;
    if let Some(d) = &n.due {
        sheet.write_datetime_with_format(r, 2, ExcelDateTime::parse_from_str(d)?, date)?;
    }
    sheet.write_string(r, 3, if n.done { "yes" } else { "" })?;
    sheet.write_string(r, 4, if n.pinned { "yes" } else { "" })?;
    sheet.write_datetime_with_format(r, 5, day(n.created_at)?, date)?;
    sheet.write_datetime_with_format(r, 6, day(n.updated_at)?, date)?;
    let meta = Meta { id: n.id.clone(), rev: n.rev.clone(), parents: n.parents.clone(), content: n.content(), created_at: n.created_at, updated_at: n.updated_at };
    sheet.write_string(r, META, to_json(&meta)?)?;
    let mut last = META;
    for part in &body[1..] {
        last += 1;
        sheet.write_string(r, last, *part)?;
    }
    sheet.set_row_height(r, 15.0 * n.body.lines().count().clamp(1, 6) as f64)?;
    Ok(last)
}

fn plain(d: Option<&Data>) -> String {
    match d {
        None | Some(Data::Empty | Data::Error(_)) => String::new(),
        Some(Data::DateTime(t)) if !t.is_duration() => {
            let (y, m, d, ..) = t.to_ymd_hms_milli();
            format!("{y:04}-{m:02}-{d:02}")
        }
        Some(Data::DateTimeIso(t)) => t.chars().take(10).collect(),
        Some(other) => other.to_string(),
    }
}

fn is_yes(d: Option<&Data>) -> bool {
    matches!(d, Some(Data::Bool(true))) || matches!(plain(d).trim().to_lowercase().as_str(), "yes" | "y" | "ya" | "x" | "1" | "true" | "done" | "✓" | "✔")
}

/// An id that depends only on the text, so the same row gives the same note each time.
fn id_from(parts: &[&str]) -> String {
    let h = format!("{}{}", hash(parts), hash(&[&hash(parts)]));
    format!("{}-{}-7{}-8{}-{}", &h[..8], &h[8..12], &h[12..15], &h[15..18], &h[18..30])
}

pub fn read(store: &Store, bytes: &[u8]) -> Result<Import> {
    if bytes.len() > MAX_FILE {
        return invalid("This file is too big. The limit is 64 MB.");
    }
    let not_excel = |_| Error::Invalid("KW cannot read this file. Choose an Excel workbook (.xlsx).".into());
    let mut book: Xlsx<_> = calamine::open_workbook_from_rs(Cursor::new(bytes)).map_err(not_excel)?;
    let mut import = Import { labels: vec![], notes: vec![], new_labels: vec![], problems: vec![] };
    let mut by_sheet: HashMap<String, String> = HashMap::new();
    if let Ok(range) = book.worksheet_range(LABELS) {
        for row in range.rows() {
            if let Ok(l) = serde_json::from_str::<Label>(&plain(row.get(1))) {
                by_sheet.insert(plain(row.first()).to_lowercase(), l.id.clone());
                import.labels.push(l);
            }
        }
    }
    let mut formats: HashMap<String, String> = HashMap::new();
    if let Ok(range) = book.worksheet_range(RICH) {
        formats.extend(range.rows().map(|row| (plain(row.first()), row.iter().skip(1).map(|c| plain(Some(c))).collect())));
    }
    let known = store.labels()?;
    let mut seen = HashSet::new();
    for name in book.sheet_names() {
        if [LABELS, DELETED, RICH].contains(&name.as_str()) {
            continue;
        }
        let Ok(range) = book.worksheet_range(&name) else {
            import.problems.push(format!("Sheet \"{name}\" could not be read."));
            continue;
        };
        let first_row = range.start().map_or(0, |s| s.0);
        let mut rows = range.rows();
        let Some(head) = rows.next() else { continue };
        let column = |want: &str| head.iter().position(|c| plain(Some(c)).trim().eq_ignore_ascii_case(want));
        let (title, body) = (column("title"), column("note"));
        if title.is_none() && body.is_none() {
            import.problems.push(format!("Sheet \"{name}\" was skipped: its first row has no Title or Note column."));
            continue;
        }
        let (due, done, pinned, meta) = (column("due"), column("done"), column("pinned"), column("kw"));
        let mut label_id = by_sheet.get(&name.to_lowercase()).cloned();
        let key = name.trim().to_lowercase();
        if label_id.is_none() && !PLAIN_SHEETS.contains(&key.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ')) {
            label_id = known.iter().chain(&import.labels).find(|l| !l.deleted && l.name.to_lowercase() == key).map(|l| l.id.clone());
            if label_id.is_none() {
                let mut l = Label {
                    id: id_from(&["label", &key]),
                    name: name.clone(),
                    description: "From an Excel file.".into(),
                    words: String::new(),
                    color: "#5f8f3f".into(),
                    checkable: due.is_some() || done.is_some(),
                    position: 1000,
                    deleted: false,
                    updated_at: now(),
                    rev: String::new(),
                    parents: vec![],
                };
                l.clean()?;
                l.rev = hash(&["", &l.content()]);
                label_id = Some(l.id.clone());
                import.new_labels.push(l.name.clone());
                import.labels.push(l);
            }
        }
        for (i, row) in rows.enumerate() {
            let at = |c: Option<usize>| c.and_then(|c| row.get(c));
            let line = first_row as usize + i + 2;
            let mut text = plain(at(body));
            if let Some(m) = meta {
                text.extend(row.iter().skip(m + 1).map(|c| plain(Some(c))));
            }
            let mut n = Note {
                id: String::new(),
                title: plain(at(title)),
                body: text,
                rich: String::new(),
                label_id: label_id.clone(),
                due: Some(plain(at(due)).trim().to_owned()).filter(|d| !d.is_empty()),
                done: is_yes(at(done)),
                pinned: is_yes(at(pinned)),
                deleted: false,
                created_at: now(),
                updated_at: now(),
                rev: String::new(),
                parents: vec![],
            };
            if n.is_blank() {
                continue;
            }
            if let Some(d) = n.due.take_if(|d| !is_date(d)) {
                import.problems.push(format!("Sheet \"{name}\", row {line}: \"{d}\" is not a date like 2027-01-31. The note comes in without a due date."));
            }
            let was = serde_json::from_str::<Meta>(&plain(at(meta))).ok().filter(|m| seen.insert(m.id.clone()));
            if let Some(m) = was {
                n.id = m.id;
                n.created_at = m.created_at;
                n.rich = formats.remove(&n.id).unwrap_or_default();
                let formatted = !n.rich.is_empty();
                if let Err(e) = n.clean() {
                    import.problems.push(format!("Sheet \"{name}\", row {line} was skipped: {e}"));
                    continue;
                }
                if formatted && n.rich.is_empty() {
                    import.problems.push(format!("Sheet \"{name}\", row {line}: the text was changed in the file, so this note loses its format."));
                }
                if n.content() == m.content {
                    (n.rev, n.parents, n.updated_at) = (m.rev, m.parents, m.updated_at);
                } else {
                    n.rev = hash(&[&m.rev, &n.content()]);
                    n.parents = [vec![m.rev], m.parents].concat();
                }
            } else {
                // A row without an id, or a copy of a row. Equal rows get a number.
                let copy = (0..).map(|k: usize| id_from(&["row", &key, &n.title, &n.body, &k.to_string()])).find(|id| !seen.contains(id));
                n.id = copy.unwrap_or_default();
                seen.insert(n.id.clone());
                if let Err(e) = n.clean() {
                    import.problems.push(format!("Sheet \"{name}\", row {line} was skipped: {e}"));
                    continue;
                }
                n.rev = hash(&["", &n.content()]);
            }
            import.notes.push(n);
        }
    }
    if let Ok(range) = book.worksheet_range(DELETED) {
        for n in range.rows().filter_map(|r| serde_json::from_str::<Note>(&plain(r.first())).ok()) {
            // A row that somebody pasted back is stronger than the mark that it was deleted.
            if n.deleted && seen.insert(n.id.clone()) {
                import.notes.push(n);
            }
        }
    }
    Ok(import)
}

pub fn plan(store: &Store, import: &Import) -> Result<Plan> {
    let mut p = Plan { new_labels: import.new_labels.clone(), problems: import.problems.clone(), ..Default::default() };
    for n in &import.notes {
        let mine = store.note(&n.id)?;
        let trashed = mine.as_ref().is_some_and(|m| m.deleted);
        match store.outcome(n)? {
            Outcome::New if n.deleted => {}
            Outcome::New => p.new += 1,
            Outcome::Same => p.unchanged += 1,
            Outcome::Older if !n.deleted && trashed => p.in_trash += 1,
            Outcome::Older => p.older += 1,
            Outcome::Newer | Outcome::Merge if n.deleted => p.deleted += usize::from(!trashed),
            Outcome::Newer | Outcome::Merge => p.updated += 1,
            Outcome::Conflict => {
                if let Some(m) = mine {
                    p.conflicts.push(Conflict {
                        id: n.id.clone(),
                        title: if m.title.is_empty() { n.title.clone() } else { m.title.clone() },
                        mine: m.body,
                        theirs: n.body.clone(),
                        mine_title: m.title,
                        theirs_title: n.title.clone(),
                    });
                }
            }
        }
    }
    Ok(p)
}

/// All or nothing. A conflict without a choice keeps both texts.
pub fn apply(store: &mut Store, import: Import, choices: &HashMap<String, Choice>, restore: bool) -> Result<()> {
    let tx = store.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    for l in import.labels {
        merge_label(&tx, l)?;
    }
    for mut n in import.notes {
        let mine = get_note(&tx, &n.id)?;
        if n.deleted && let Some(m) = &mine {
            // The file has no text for deleted notes. Ours stays, so the trash can still show it.
            (n.title, n.body, n.rich) = (m.title.clone(), m.body.clone(), m.rich.clone());
        }
        let choice = choices.get(&n.id).copied().unwrap_or(Choice::Both);
        let what = merge_note(&tx, n.clone(), choice)?;
        if restore && what == Outcome::Older && !n.deleted && let Some(m) = mine.filter(|m| m.deleted) {
            let mut back = Note { deleted: false, updated_at: now(), parents: [vec![m.rev.clone()], m.parents.clone()].concat(), ..m };
            if back.is_blank() {
                (back.title, back.body, back.rich) = (n.title, n.body, n.rich);
            }
            back.clean()?;
            back.rev = hash(&[&back.parents[0], &back.content()]);
            put_note(&tx, &back, true, None)?;
        }
    }
    tx.commit()?;
    Ok(())
}
