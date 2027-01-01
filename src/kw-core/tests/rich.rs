use calamine::{Data, Reader, Xlsx};
use kw_core::excel;
use kw_core::merge::Outcome;
use kw_core::store::{Filter, NoteDraft, Patch, Store};
use kw_core::{Error, Note};
use std::collections::HashMap;
use std::io::Cursor;

fn bold(text: &str) -> String {
    format!(r#"{{"type":"doc","content":[{{"type":"paragraph","content":[{{"type":"text","marks":[{{"type":"bold"}}],"text":"{text}"}}]}}]}}"#)
}

fn add(s: &mut Store, title: &str, rich: &str) -> Note {
    s.create_note(NoteDraft { title: title.into(), rich: rich.into(), ..Default::default() }).unwrap()
}

fn set(s: &mut Store, id: &str, rich: &str) -> Note {
    s.patch_note(id, Patch { body: Some(String::new()), rich: Some(rich.into()), ..Default::default() }).unwrap()
}

fn get(s: &Store, id: &str) -> Note {
    s.note(id).unwrap().unwrap()
}

fn exchange(a: &mut Store, b: &mut Store) {
    let (l, n) = a.share(&[], &[]).unwrap();
    b.merge(l, n).unwrap();
    let (l, n) = b.share(&[], &[]).unwrap();
    a.merge(l, n).unwrap();
}

/// This output is in the databases. If it changes, every formatted note that exists loses its format.
#[test]
fn the_plain_text_has_the_lists_and_never_changes() {
    let doc = r#"{"type":"doc","content":[
        {"type":"heading","attrs":{"level":1},"content":[{"type":"text","text":"Trip"}]},
        {"type":"paragraph"},
        {"type":"paragraph","content":[{"type":"text","text":"a "},{"type":"text","marks":[{"type":"bold"}],"text":"b"},{"type":"hardBreak"},{"type":"text","text":"c"}]},
        {"type":"orderedList","attrs":{"start":3},"content":[
            {"type":"listItem","content":[{"type":"paragraph","content":[{"type":"text","text":"three"}]},
                {"type":"bulletList","content":[{"type":"listItem","content":[{"type":"paragraph","content":[{"type":"text","text":"in"}]}]}]}]},
            {"type":"listItem","content":[{"type":"paragraph","content":[{"type":"text","text":"four"}]}]}]},
        {"type":"taskList","content":[
            {"type":"taskItem","attrs":{"checked":true},"content":[{"type":"paragraph","content":[{"type":"text","text":"done"}]}]},
            {"type":"taskItem","attrs":{"checked":false},"content":[{"type":"paragraph","content":[{"type":"text","text":"open"}]}]}]},
        {"type":"horizontalRule"},
        {"type":"blockquote","content":[{"type":"paragraph","content":[{"type":"text","text":"said"}]}]}]}"#;
    let n = add(&mut Store::memory().unwrap(), "", doc);
    assert_eq!(n.body, "Trip\n\na b\nc\n3. three\n  - in\n4. four\n[x] done\n[ ] open\n---\nsaid");
}

#[test]
fn a_formatted_note_is_found_by_its_words_and_not_by_its_format() {
    let mut s = Store::memory().unwrap();
    let n = add(&mut s, "", &bold("milk"));
    assert_eq!((n.body.as_str(), n.rich.clone()), ("milk", bold("milk")));
    let find = |q: &str| s.list(&Filter { query: q.into(), ..Default::default() }).unwrap().len();
    assert_eq!((find("milk"), find("paragraph")), (1, 0));
}

#[test]
fn a_damaged_format_is_refused_and_the_note_stays() {
    let mut s = Store::memory().unwrap();
    let n = add(&mut s, "", &bold("milk"));
    for bad in ["{", "[]", "3", r#"{"type":"text","text":"x"}"#] {
        assert!(matches!(s.patch_note(&n.id, Patch { rich: Some(bad.into()), ..Default::default() }), Err(Error::Invalid(_))), "{bad}");
    }
    assert_eq!(get(&s, &n.id), n);
}

#[test]
fn a_plain_text_from_outside_replaces_the_format() {
    let mut s = Store::memory().unwrap();
    let n = add(&mut s, "", &bold("milk"));
    let n = s.patch_note(&n.id, Patch { body: Some("bread".into()), ..Default::default() }).unwrap();
    assert_eq!((n.body.as_str(), n.rich.as_str()), ("bread", ""));
}

#[test]
fn a_tick_keeps_the_format() {
    let mut s = Store::memory().unwrap();
    let n = add(&mut s, "", &bold("milk"));
    assert_eq!(s.patch_note(&n.id, Patch { done: Some(true), ..Default::default() }).unwrap().rich, bold("milk"));
}

#[test]
fn control_characters_in_the_text_do_not_cost_the_format() {
    let n = add(&mut Store::memory().unwrap(), "", &bold(r"a\u0001b\u007fc"));
    assert_eq!(n.body, "abc");
    assert!(!n.rich.is_empty());
}

#[test]
fn an_editor_that_saves_again_makes_no_copy_but_a_change_underneath_does() {
    let mut s = Store::memory().unwrap();
    let n = add(&mut s, "", &bold("one"));
    let save = |s: &mut Store, seen: &str, new: &str| {
        let p = Patch { body: Some(String::new()), rich: Some(new.into()), seen_body: Some(String::new()), seen_rich: Some(seen.into()), ..Default::default() };
        s.patch_note(&n.id, p).unwrap();
        s.list(&Filter::default()).unwrap().len()
    };
    assert_eq!(save(&mut s, &bold("one"), &bold("two")), 1);
    // The editor still thinks that the text is "one".
    assert_eq!(save(&mut s, &bold("one"), &bold("three")), 2);
}

#[test]
fn a_plain_note_becomes_formatted_without_a_copy() {
    let mut s = Store::memory().unwrap();
    let n = s.create_note(NoteDraft { body: "milk".into(), ..Default::default() }).unwrap();
    let p = Patch { body: Some(String::new()), rich: Some(bold("milk")), seen_body: Some("milk".into()), seen_rich: Some(String::new()), ..Default::default() };
    assert_eq!(s.patch_note(&n.id, p).unwrap().rich, bold("milk"));
    assert_eq!(s.list(&Filter::default()).unwrap().len(), 1);
}

#[test]
fn only_a_new_format_is_also_a_change_and_it_syncs() {
    let (mut a, mut b) = (Store::memory().unwrap(), Store::memory().unwrap());
    let n = a.create_note(NoteDraft { body: "milk".into(), ..Default::default() }).unwrap();
    exchange(&mut a, &mut b);
    set(&mut a, &n.id, &bold("milk"));
    exchange(&mut a, &mut b);
    assert_eq!(get(&b, &n.id).rich, bold("milk"));
    // A tick there and a format here: both stay.
    b.patch_note(&n.id, Patch { done: Some(true), ..Default::default() }).unwrap();
    set(&mut a, &n.id, &bold("milk and tea"));
    exchange(&mut a, &mut b);
    for s in [&a, &b] {
        let n = get(s, &n.id);
        assert_eq!((n.rich, n.body.as_str(), n.done), (bold("milk and tea"), "milk and tea", true));
        assert_eq!(s.list(&Filter::default()).unwrap().len(), 1);
    }
}

#[test]
fn two_changed_texts_both_keep_their_format() {
    let (mut a, mut b) = (Store::memory().unwrap(), Store::memory().unwrap());
    let n = add(&mut a, "t", &bold("base"));
    exchange(&mut a, &mut b);
    set(&mut a, &n.id, &bold("from a"));
    set(&mut b, &n.id, &bold("from b"));
    exchange(&mut a, &mut b);
    exchange(&mut a, &mut b);
    let all = |s: &Store| {
        let mut v: Vec<_> = s.list(&Filter::default()).unwrap().iter().map(|r| get(s, &r.id).rich).collect();
        v.sort();
        v
    };
    assert_eq!(all(&a), [bold("from a"), bold("from b")]);
    assert_eq!(all(&a), all(&b));
}

#[test]
fn a_record_whose_format_has_another_text_keeps_the_text() {
    let (mut a, mut b) = (Store::memory().unwrap(), Store::memory().unwrap());
    let mut n = add(&mut a, "t", &bold("old"));
    n.body = "new".into();
    assert_eq!(b.merge_note(n.clone(), kw_core::merge::Choice::Both).unwrap(), Outcome::New);
    let n = get(&b, &n.id);
    assert_eq!((n.body.as_str(), n.rich.as_str()), ("new", ""));
}

#[test]
fn a_record_from_before_the_formats_can_be_read() {
    let n = Store::memory().unwrap().create_note(NoteDraft { body: "x".into(), ..Default::default() }).unwrap();
    let mut json = serde_json::to_value(&n).unwrap();
    json.as_object_mut().unwrap().remove("rich");
    assert_eq!(serde_json::from_value::<Note>(json).unwrap(), n);
}

fn load(s: &mut Store, bytes: &[u8]) -> excel::Plan {
    let i = excel::read(s, bytes).unwrap();
    let plan = excel::plan(s, &i).unwrap();
    excel::apply(s, i, &HashMap::new(), false).unwrap();
    plan
}

/// Opens the file, replaces one text in all cells, and saves it.
fn replace(bytes: &[u8], from: &str, to: &str) -> Vec<u8> {
    let mut x: Xlsx<_> = calamine::open_workbook_from_rs(Cursor::new(bytes)).unwrap();
    let mut w = rust_xlsxwriter::Workbook::new();
    for name in x.sheet_names() {
        let sheet = w.add_worksheet().set_name(&name).unwrap();
        for (r, row) in x.worksheet_range(&name).unwrap().rows().enumerate() {
            for (c, v) in row.iter().enumerate().filter(|(_, v)| !matches!(v, Data::Empty | Data::DateTime(_))) {
                let v = v.to_string();
                sheet.write_string(r as u32, c as u16, if v == from { to } else { &v }).unwrap();
            }
        }
    }
    w.save_to_buffer().unwrap()
}

#[test]
fn excel_keeps_the_format_also_of_a_long_note() {
    let (mut a, mut b) = (Store::memory().unwrap(), Store::memory().unwrap());
    let long = bold(&"é😀 ".repeat(30_000));
    let ids = [add(&mut a, "short", &bold("milk")).id, add(&mut a, "long", &long).id];
    let file = excel::export(&mut a, None).unwrap();
    assert_eq!(load(&mut b, &file).new, 2);
    assert_eq!((get(&b, &ids[0]).rich, get(&b, &ids[1]).rich), (bold("milk"), long));
    let again = load(&mut a, &file);
    assert_eq!((again.unchanged, again.updated, again.problems.len()), (2, 0, 0));
}

#[test]
fn excel_keeps_the_format_when_the_title_changes_and_says_so_when_the_text_changes() {
    let mut a = Store::memory().unwrap();
    let n = add(&mut a, "shop", &bold("milk"));
    let file = excel::export(&mut a, None).unwrap();
    assert_eq!(load(&mut a, &replace(&file, "shop", "market")).problems.len(), 0);
    assert_eq!((get(&a, &n.id).title.as_str(), get(&a, &n.id).rich), ("market", bold("milk")));
    let file = excel::export(&mut a, None).unwrap();
    let plan = load(&mut a, &replace(&file, "milk", "bread"));
    assert_eq!((plan.updated, plan.problems.len()), (1, 1));
    assert_eq!((get(&a, &n.id).body.as_str(), get(&a, &n.id).rich.as_str()), ("bread", ""));
}

#[test]
fn a_deleted_note_leaves_no_text_in_the_file_or_after_the_trash_is_emptied() {
    let mut a = Store::memory().unwrap();
    let n = add(&mut a, "t", &bold("secret"));
    a.set_deleted(&n.id, true).unwrap();
    let file = excel::export(&mut a, None).unwrap();
    let mut x: Xlsx<_> = calamine::open_workbook_from_rs(Cursor::new(file)).unwrap();
    for name in x.sheet_names() {
        assert!(!format!("{:?}", x.worksheet_range(&name).unwrap()).contains("secret"));
    }
    a.empty_trash(i64::MAX).unwrap();
    assert_eq!(get(&a, &n.id).rich, "");
}

#[test]
fn notes_from_before_the_formats_open_unchanged() {
    let dir = std::env::temp_dir().join(format!("kw-{}", uuid::Uuid::now_v7()));
    let path = dir.join("kw.db");
    let n = Store::open(&path).unwrap().create_note(NoteDraft { body: "old".into(), ..Default::default() }).unwrap();
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("DROP TABLE days; ALTER TABLE notes DROP COLUMN rich; ALTER TABLE labels DROP COLUMN words; PRAGMA user_version=1;").unwrap();
    drop(db);
    let s = Store::open(&path).unwrap();
    assert_eq!(get(&s, &n.id), n);
    // The same content must keep its fingerprint, or each old Excel file would look edited.
    assert_eq!(n.content(), kw_core::model::hash(&[&n.id, "", "old", "", "", "0", "0", "0"]));
    std::fs::remove_dir_all(dir).unwrap();
}

/// Without the word in the text, a note with only a picture would be empty, and the list would hide it.
#[test]
fn a_note_with_only_a_picture_is_a_note_and_goes_through_excel() {
    let src = format!("data:image/jpeg;base64,{}", "/9j4".repeat(50_000));
    let doc = format!(r#"{{"type":"doc","content":[{{"type":"image","attrs":{{"src":"{src}"}}}},{{"type":"paragraph"}}]}}"#);
    let mut s = Store::memory().unwrap();
    let n = add(&mut s, "", &doc);
    assert_eq!(n.body, "[image]\n");
    assert_eq!(s.list(&Filter::default()).unwrap().len(), 1);

    let file = excel::export(&mut s, None).unwrap();
    let mut other = Store::memory().unwrap();
    let import = excel::read(&other, &file).unwrap();
    excel::apply(&mut other, import, &HashMap::new(), false).unwrap();
    assert_eq!(get(&other, &n.id).rich, doc);
}
