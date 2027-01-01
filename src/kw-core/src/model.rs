use crate::{Result, invalid};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// A body bigger than this is refused. It keeps one note from blocking a sync or an export.
pub const MAX_BODY: usize = 1_000_000;
pub const MAX_TITLE: usize = 500;
/// Old revisions beyond this are forgotten. The worst result is one extra copy of a note, never a lost one.
const MAX_PARENTS: usize = 64;

/// `rev` names this version of the record. `parents` are the versions that it replaces, newest first.
/// With them, two devices can tell "newer" from "changed on both sides" without a common clock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub body: String,
    pub label_id: Option<String>,
    /// `YYYY-MM-DD`: a day, not a moment, so it has no time zone.
    pub due: Option<String>,
    pub done: bool,
    pub pinned: bool,
    pub deleted: bool,
    pub created_at: i64,
    pub updated_at: i64,
    pub rev: String,
    pub parents: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Label {
    pub id: String,
    pub name: String,
    pub description: String,
    pub color: String,
    /// Notes with this label have a tick box and a due date.
    pub checkable: bool,
    pub position: i64,
    pub deleted: bool,
    pub updated_at: i64,
    pub rev: String,
    pub parents: Vec<String>,
}

/// Hashes the parts with their lengths, so ("ab","c") and ("a","bc") are different.
pub fn hash(parts: &[&str]) -> String {
    let mut h = Sha256::new();
    for p in parts {
        h.update((p.len() as u64).to_le_bytes());
        h.update(p.as_bytes());
    }
    h.finalize().iter().take(10).map(|b| format!("{b:02x}")).collect()
}

impl Note {
    /// A fingerprint of what the user can change. Excel import uses it to see a changed row.
    pub fn content(&self) -> String {
        hash(&[
            &self.id,
            &self.title,
            &self.body,
            self.label_id.as_deref().unwrap_or(""),
            self.due.as_deref().unwrap_or(""),
            if self.done { "1" } else { "0" },
            if self.pinned { "1" } else { "0" },
            if self.deleted { "1" } else { "0" },
        ])
    }

    pub fn same_text(&self, other: &Self) -> bool {
        self.title == other.title && self.body == other.body
    }

    /// Makes the record safe to store. It is used for the editor, for Excel and for data from another device.
    pub fn clean(&mut self) -> Result<()> {
        check_id(&self.id)?;
        if let Some(l) = &self.label_id {
            check_id(l)?;
        }
        self.title = clean_text(&self.title).replace(['\n', '\t'], " ").trim().to_owned();
        self.body = clean_text(&self.body);
        if self.title.chars().count() > MAX_TITLE {
            return invalid(format!("The title is too long. The limit is {MAX_TITLE} characters."));
        }
        if self.body.len() > MAX_BODY {
            return invalid("This note is too long. The limit is about one million characters.");
        }
        if self.due.as_deref().is_some_and(|d| !is_date(d)) {
            return invalid("This due date does not exist.");
        }
        self.parents.truncate(MAX_PARENTS);
        Ok(())
    }

    pub fn is_blank(&self) -> bool {
        self.title.trim().is_empty() && self.body.trim().is_empty()
    }
}

impl Label {
    pub fn content(&self) -> String {
        hash(&[
            &self.id,
            &self.name,
            &self.description,
            &self.color,
            if self.checkable { "1" } else { "0" },
            &self.position.to_string(),
            if self.deleted { "1" } else { "0" },
        ])
    }

    pub fn clean(&mut self) -> Result<()> {
        check_id(&self.id)?;
        self.name = clean_text(&self.name).replace(['\n', '\t'], " ").trim().to_owned();
        self.description = clean_text(&self.description).trim().to_owned();
        if self.name.is_empty() {
            return invalid("Give the label a name.");
        }
        if self.name.chars().count() > 40 {
            return invalid("The label name is too long. The limit is 40 characters.");
        }
        if self.description.chars().count() > 500 {
            return invalid("The description is too long. The limit is 500 characters.");
        }
        // The color goes into a style, so only #rrggbb is accepted.
        if !(self.color.len() == 7 && self.color.starts_with('#') && self.color[1..].bytes().all(|b| b.is_ascii_hexdigit())) {
            return invalid("Choose a color for the label.");
        }
        self.parents.truncate(MAX_PARENTS);
        Ok(())
    }
}

fn check_id(id: &str) -> Result<()> {
    if uuid::Uuid::try_parse(id).is_ok_and(|u| u.as_hyphenated().to_string() == id) { Ok(()) } else { invalid("A record has a damaged id.") }
}

/// Unix line ends, and no control characters: XML, and so Excel, cannot hold them.
fn clean_text(s: &str) -> String {
    s.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|&c| c == '\n' || c == '\t' || !(c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}')))
        .collect()
}

pub fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' || !b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) {
        return false;
    }
    let (y, m, d): (u32, u32, u32) = (s[..4].parse().unwrap_or(0), s[5..7].parse().unwrap_or(0), s[8..].parse().unwrap_or(0));
    y >= 1900 && (1..=12).contains(&m) && d >= 1 && d <= days_in(y, m)
}

pub fn days_in(year: u32, month: u32) -> u32 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
