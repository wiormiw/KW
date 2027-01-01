//! Finds the notes that answer a question, without any AI. A provider can then write a text from them.
//!
//! The question gives up to four things: a label ("tasks"), a time ("2027", "next week"), a state ("done", "overdue")
//! and a topic (all other words). The notes that fit are the answer. If a label has no note that fits, all its notes are.

use crate::model::{Label, Note, days_in};
use crate::store::{Store, fts_query, note_from};
use crate::{GOALS, KNOWLEDGE, Result, SLICE_OF_LIFE, TASK};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Found {
    Match,
    /// Nothing fits the time or the topic, so these are all notes of the label.
    WholeLabel,
    Nothing,
}

#[derive(Debug, Serialize)]
pub struct Answer {
    pub found: Found,
    pub label: Option<String>,
    /// The time that KW understood, for example `2027` or `2027-01-04 to 2027-01-10`.
    pub when: Option<String>,
    pub notes: Vec<Note>,
}

const LIMIT: usize = 50;

const STOP: &str = "a an and any about are all am at be by can could did do does every find for from get give had has have how i in is it its \
list many me mine my need note notes of on or our please s should show so tell that the there these this to up was we were what whats when \
where which who why will with write written wrote year month week due day \
ada adalah aku apa apakah bagaimana berapa buat cari catatan dalam dan dari di gimana gua gue ingin itu ini kapan ke kita mana mau milik \
punya saja saya semua siapa soal tahun bulan minggu hari tampilkan tentang tolong untuk yang";

fn synonyms(id: &str) -> &'static [&'static str] {
    match id {
        TASK => &["task", "todo", "tugas", "pekerjaan"],
        GOALS => &["goal", "tujuan", "target", "resolution", "resolusi"],
        KNOWLEDGE => &["knowledge", "pengetahuan", "ilmu"],
        SLICE_OF_LIFE => &["recehan", "receh"],
        _ => &[],
    }
}

fn single(word: &str) -> &str {
    word.strip_suffix('s').filter(|w| w.chars().count() > 2 && !w.ends_with('s')).unwrap_or(word)
}

/// A calendar day as days since 1970-01-01 (Howard Hinnant's algorithm).
fn to_days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

fn from_days(z: i64) -> String {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{:02}", yoe + era * 400 + i64::from(m <= 2), doy - (153 * mp + 2) / 5 + 1)
}

struct When {
    from: String,
    to: String,
    /// The words that a note about this time can have in its title, for example `2027`.
    text: Option<String>,
}

fn month_range(y: i64, m: i64, text: Option<String>) -> When {
    When { from: format!("{y:04}-{m:02}-01"), to: format!("{y:04}-{m:02}-{:02}", days_in(y as u32, m as u32)), text }
}

fn month_of(word: &str) -> Option<i64> {
    const MONTHS: [&[&str]; 12] = [
        &["january", "januari", "jan"], &["february", "februari", "feb"], &["march", "maret", "mar"], &["april", "apr"],
        &["mei"], &["june", "juni", "jun"], &["july", "juli", "jul"], &["august", "agustus", "aug"],
        &["september", "sept", "sep"], &["october", "oktober", "oct"], &["november", "nov"], &["december", "desember", "dec"],
    ];
    MONTHS.iter().position(|names| names.contains(&word)).map(|i| i as i64 + 1)
}

/// Reads the time and removes its words from the question.
fn when(words: &mut Vec<String>, today: &str) -> Option<When> {
    let num = |s: &str| s.parse::<i64>().unwrap_or(0);
    let (y, m, d) = (num(today.get(..4)?), num(today.get(5..7)?), num(today.get(8..10)?));
    let now = to_days(y, m, d);
    let monday = now - (now + 3).rem_euclid(7); // 1970-01-01 was a Thursday
    let mut take = |phrases: &[&str]| -> bool {
        for p in phrases {
            let p: Vec<&str> = p.split(' ').collect();
            if let Some(i) = words.windows(p.len()).position(|w| w.iter().zip(&p).all(|(a, b)| a == b)) {
                words.drain(i..i + p.len());
                return true;
            }
        }
        false
    };
    let span = |from: i64, to: i64| Some(When { from: from_days(from), to: from_days(to), text: None });
    let year = |y: i64| Some(When { from: format!("{y:04}-01-01"), to: format!("{y:04}-12-31"), text: Some(y.to_string()) });
    if take(&["day after tomorrow", "lusa"]) {
        return span(now + 2, now + 2);
    }
    if take(&["today", "tonight", "hari ini"]) {
        return span(now, now);
    }
    if take(&["tomorrow", "besok"]) {
        return span(now + 1, now + 1);
    }
    if take(&["yesterday", "kemarin"]) {
        return span(now - 1, now - 1);
    }
    for (phrases, shift) in [(["this week", "minggu ini"], 0), (["next week", "minggu depan"], 7), (["last week", "minggu lalu"], -7)] {
        if take(&phrases) {
            return span(monday + shift, monday + shift + 6);
        }
    }
    for (phrases, shift) in [(["this month", "bulan ini"], 0), (["next month", "bulan depan"], 1), (["last month", "bulan lalu"], -1)] {
        if take(&phrases) {
            let n = y * 12 + m - 1 + shift;
            return Some(month_range(n.div_euclid(12), n.rem_euclid(12) + 1, None));
        }
    }
    for (phrases, shift) in [(["this year", "tahun ini"], 0), (["next year", "tahun depan"], 1), (["last year", "tahun lalu"], -1)] {
        if take(&phrases) {
            return year(y + shift);
        }
    }
    let named_year = words.iter().position(|w| w.len() == 4 && matches!(w.parse::<i64>(), Ok(1900..=2199)));
    // "may" is a month only next to a year: "what may I eat" is not about May.
    let month = words.iter().enumerate().find_map(|(i, w)| month_of(w).or((w == "may" && named_year.is_some_and(|y| y.abs_diff(i) == 1)).then_some(5)).map(|m| (i, m)));
    let found = named_year.map(|i| num(&words[i]));
    match (month, found) {
        (Some((i, m)), found) => {
            let name = words[i].clone();
            words.retain(|w| *w != name && found.is_none_or(|y| *w != y.to_string()));
            // Without a year, the next such month.
            let year = found.unwrap_or(if m < num(&today[5..7]) { y + 1 } else { y });
            Some(month_range(year, m, Some(name)))
        }
        (None, Some(y)) => {
            words.retain(|w| *w != y.to_string());
            year(y)
        }
        _ => None,
    }
}

/// `today` is the local date of the user, as `YYYY-MM-DD`.
pub fn find(store: &Store, question: &str, today: &str) -> Result<Answer> {
    let mut words: Vec<String> = question.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(Into::into).take(60).collect();
    let when = when(&mut words, today);

    let mut take_any = |list: &[&str]| {
        let before = words.len();
        words.retain(|w| !list.contains(&w.as_str()));
        words.len() != before
    };
    let overdue = take_any(&["overdue", "telat", "terlambat"]);
    let open = take_any(&["open", "unfinished", "pending", "undone", "outstanding", "remaining", "left", "belum"]) || overdue;
    let done = take_any(&["done", "finished", "completed", "selesai", "beres"]) && !open;

    let label = store.labels()?.into_iter().find(|l| {
        let name: Vec<String> = l.name.to_lowercase().split_whitespace().map(|w| single(w).to_owned()).collect();
        if let Some(i) = words.windows(name.len().max(1)).position(|w| w.iter().map(|w| single(w)).eq(name.iter().map(String::as_str))) {
            words.drain(i..i + name.len());
            return true;
        }
        let before = words.len();
        // Both forms: the last letter of "tugas" is not a plural.
        words.retain(|w| !synonyms(&l.id).iter().any(|s| *s == w || *s == single(w)));
        words.len() != before
    });
    let stop: Vec<&str> = STOP.split_whitespace().collect();
    words.retain(|w| !stop.contains(&w.as_str()));

    let nothing_asked = label.is_none() && when.is_none() && words.is_empty() && !open && !done;
    let mut notes = if nothing_asked { vec![] } else { matches(store, label.as_ref(), when.as_ref(), &words, today, overdue)? };
    let state = |n: &Note| !(open && n.done || done && !n.done);
    notes.retain(state);
    let mut found = if notes.is_empty() { Found::Nothing } else { Found::Match };
    if notes.is_empty() && let Some(l) = &label && !overdue && !done {
        notes = matches(store, Some(l), None, &[], today, false)?;
        notes.retain(state);
        if !notes.is_empty() {
            found = Found::WholeLabel;
        }
    }
    Ok(Answer { found, label: label.map(|l| l.name), when: when.map(|w| w.text.unwrap_or_else(|| if w.from == w.to { w.from } else { format!("{} to {}", w.from, w.to) })), notes })
}

fn matches(store: &Store, label: Option<&Label>, when: Option<&When>, words: &[String], today: &str, overdue: bool) -> Result<Vec<Note>> {
    // All words first. If no note has all of them, any of them.
    for join in [" ", " OR "] {
        let fts = fts_query(&words.join(" "), join);
        // A time fits by the due date, or by its name in the title (best) or in the text.
        let sql = format!(
            "SELECT n.* FROM notes n LEFT JOIN labels l ON l.id=n.label_id AND l.deleted=0 {}
             WHERE n.deleted=0 AND (n.title<>'' OR n.body<>'') AND (?1 IS NULL OR l.id=?1)
               AND (?2 IS NULL OR n.due BETWEEN ?2 AND ?3 OR (?4 IS NOT NULL AND n.due IS NULL AND (instr(lower(n.title),?4) OR instr(lower(n.body),?4)))
                    OR (?4 IS NOT NULL AND instr(lower(n.title),?4)))
               AND (?5=0 OR n.due<?6) AND {}
             ORDER BY n.done, ?4 IS NOT NULL AND instr(lower(n.title),?4)>0 DESC, {} n.due IS NULL, n.due, n.pinned DESC, n.updated_at DESC LIMIT {LIMIT}",
            if fts.is_empty() { "" } else { "JOIN notes_fts ON notes_fts.rowid=n.n" },
            if fts.is_empty() { "?7=''" } else { "notes_fts MATCH ?7" },
            if fts.is_empty() { "" } else { "bm25(notes_fts, 8.0, 1.0)," },
        );
        let mut q = store.db.prepare_cached(&sql)?;
        let rows = q.query_map(
            rusqlite::params![label.map(|l| &l.id), when.map(|w| &w.from), when.map(|w| &w.to), when.and_then(|w| w.text.as_ref()), overdue, today, fts],
            note_from,
        )?;
        let notes: Vec<Note> = rows.collect::<rusqlite::Result<_>>()?;
        if !notes.is_empty() || words.len() < 2 {
            return Ok(notes);
        }
    }
    Ok(vec![])
}

/// The notes as text for an AI provider, with the numbers that the answer can point to.
/// Returns how many notes fit, because a provider has a limit for the question.
pub fn context(notes: &[Note], labels: &[Label], limit: usize) -> (String, usize) {
    let mut out = String::new();
    for (i, n) in notes.iter().enumerate() {
        let label = n.label_id.as_ref().and_then(|id| labels.iter().find(|l| l.id == *id)).map_or("none", |l| &l.name);
        let state = if n.done { "done" } else { "not done" };
        let body: String = n.body.chars().take(4000).collect();
        let one = format!("[{}] {}\nlabel: {label}; due: {}; state: {state}\n{body}\n\n", i + 1, n.title, n.due.as_deref().unwrap_or("none"));
        if i > 0 && out.len() + one.len() > limit {
            return (out, i);
        }
        out.push_str(&one);
    }
    (out, notes.len())
}
