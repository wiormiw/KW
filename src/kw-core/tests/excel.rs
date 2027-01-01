use calamine::{Data, Reader, Xlsx};
use kw_core::excel::{self, Import};
use kw_core::merge::Choice;
use kw_core::store::{Filter, NoteDraft, Patch, Store, View};
use kw_core::{Error, KNOWLEDGE, Note, TASK};
use std::collections::HashMap;
use std::io::Cursor;

fn add(s: &mut Store, title: &str, body: &str, label: Option<&str>) -> Note {
    s.create_note(NoteDraft { title: title.into(), body: body.into(), label_id: label.map(Into::into), ..Default::default() }).unwrap()
}

fn all(s: &Store) -> Vec<(String, String)> {
    let mut v: Vec<_> = s.list(&Filter { limit: 1000, ..Default::default() }).unwrap().into_iter()
        .map(|r| { let n = s.note(&r.id).unwrap().unwrap(); (n.title, n.body) }).collect();
    v.sort();
    v
}

fn load(s: &mut Store, bytes: &[u8]) -> excel::Plan {
    let i = excel::read(s, bytes).unwrap();
    let plan = excel::plan(s, &i).unwrap();
    excel::apply(s, i, &HashMap::new(), false).unwrap();
    plan
}

type Cells = Vec<(String, Vec<Vec<Data>>)>;

/// What a person, or another office program, does: open the file, change cells, save it without our formats.
fn edited(bytes: &[u8], change: impl FnOnce(&mut Cells)) -> Vec<u8> {
    let mut x: Xlsx<_> = calamine::open_workbook_from_rs(Cursor::new(bytes)).unwrap();
    let mut cells: Cells = x.sheet_names().into_iter()
        .map(|n| { let r = x.worksheet_range(&n).unwrap(); (n, r.rows().map(<[Data]>::to_vec).collect()) }).collect();
    change(&mut cells);
    book(&cells)
}

fn book(cells: &Cells) -> Vec<u8> {
    let mut w = rust_xlsxwriter::Workbook::new();
    let date = rust_xlsxwriter::Format::new().set_num_format("yyyy-mm-dd");
    for (name, rows) in cells {
        let sheet = w.add_worksheet().set_name(name).unwrap();
        for (r, row) in rows.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                let (r, c) = (r as u32, c as u16);
                match v {
                    Data::Empty => {}
                    Data::Bool(b) => { sheet.write_boolean(r, c, *b).unwrap(); }
                    Data::Float(f) => { sheet.write_number(r, c, *f).unwrap(); }
                    Data::DateTime(d) => { sheet.write_number_with_format(r, c, d.as_f64(), &date).unwrap(); }
                    other => { sheet.write_string(r, c, other.to_string()).unwrap(); }
                }
            }
        }
    }
    w.save_to_buffer().unwrap()
}

fn text(s: &str) -> Data {
    Data::String(s.into())
}

fn sheet<'a>(c: &'a mut Cells, name: &str) -> &'a mut Vec<Vec<Data>> {
    &mut c.iter_mut().find(|s| s.0 == name).unwrap().1
}

#[test]
fn every_text_survives_the_trip_through_excel() {
    let mut a = Store::memory().unwrap();
    let long = format!("  {}😀{}\n ", "x".repeat(32_765), "é\n".repeat(40_000));
    for (i, t) in ["=1+1", "_x0041_ and _x000D_", " \n lead and trail \n\n", "tab\there", "\"quotes\" <b>&amp;</b>", "日本語 🌿", "+62 812", "'", "-", "0012", "2027-01-01", "TRUE", &long].into_iter().enumerate() {
        add(&mut a, &format!("note {i}"), t, Some(KNOWLEDGE));
        if i < 12 { add(&mut a, t.trim(), "", None); }
    }
    let odd = a.save_label(None, "a/b: [what]? * and a very long name", "", "", "#112233", true).unwrap();
    let twin = a.save_label(None, "a-b- -what-- - and a very long name", "", "", "#112233", false).unwrap();
    let history = a.save_label(None, "History", "", "", "#112233", false).unwrap();
    for l in [&odd.id, &twin.id, &history.id] { add(&mut a, "odd", l, Some(l)); }
    let file = excel::export(&mut a, None).unwrap();

    let same = excel::read(&a, &file).unwrap();
    let plan = excel::plan(&a, &same).unwrap();
    assert_eq!((plan.new, plan.updated, plan.conflicts.len(), plan.problems.len()), (0, 0, 0, 0), "{plan:?}");

    let mut b = Store::memory().unwrap();
    load(&mut b, &file);
    assert_eq!(all(&a), all(&b));
    assert_eq!(a.labels().unwrap().len(), b.labels().unwrap().len());
    let plan = load(&mut b, &file);
    assert_eq!((plan.new, plan.updated), (0, 0));
    // Another program that saves the file changes nothing.
    let plan = load(&mut b, &edited(&file, |_| {}));
    assert_eq!((plan.new, plan.updated, plan.conflicts.len()), (0, 0, 0));
}

#[test]
fn a_task_keeps_its_date_its_tick_and_its_pin() {
    let mut a = Store::memory().unwrap();
    let n = a.create_note(NoteDraft { title: "t".into(), due: Some("2027-02-28".into()), label_id: Some(TASK.into()), ..Default::default() }).unwrap();
    a.patch_note(&n.id, Patch { done: Some(true), pinned: Some(true), ..Default::default() }).unwrap();
    let file = excel::export(&mut a, None).unwrap();
    let mut b = Store::memory().unwrap();
    load(&mut b, &file);
    let got = b.note(&n.id).unwrap().unwrap();
    assert_eq!((got.due.as_deref(), got.done, got.pinned, got.created_at), (Some("2027-02-28"), true, true, n.created_at));
}

#[test]
fn only_the_chosen_labels_are_exported() {
    let mut a = Store::memory().unwrap();
    add(&mut a, "k", "", Some(KNOWLEDGE));
    add(&mut a, "t", "", Some(TASK));
    let file = excel::export(&mut a, Some(&[TASK.into()])).unwrap();
    let mut b = Store::memory().unwrap();
    load(&mut b, &file);
    assert_eq!(all(&b), [("t".into(), String::new())]);
}

#[test]
fn a_cell_that_was_changed_in_excel_updates_the_note() {
    let mut a = Store::memory().unwrap();
    let n = add(&mut a, "old", "body", Some(TASK));
    let file = excel::export(&mut a, None).unwrap();
    let file = edited(&file, |c| {
        let s = sheet(c, "Task");
        s[1][0] = text("new");
        s[1][2] = text("2027-03-04");
        s[1][3] = text("x");
    });
    let plan = load(&mut a, &file);
    assert_eq!(plan.updated, 1);
    let got = a.note(&n.id).unwrap().unwrap();
    assert_eq!((got.title.as_str(), got.body.as_str(), got.due.as_deref(), got.done), ("new", "body", Some("2027-03-04"), true));
    assert_eq!(load(&mut a, &file).updated, 0);
}

#[test]
fn a_change_in_excel_and_in_the_app_asks_and_keeps_both_by_default() {
    let mut a = Store::memory().unwrap();
    let n = add(&mut a, "t", "base", Some(TASK));
    let file = excel::export(&mut a, None).unwrap();
    a.patch_note(&n.id, Patch { body: Some("in the app".into()), ..Default::default() }).unwrap();
    let file = edited(&file, |c| sheet(c, "Task")[1][1] = text("in excel"));
    let i = excel::read(&a, &file).unwrap();
    let plan = excel::plan(&a, &i).unwrap();
    assert_eq!(plan.conflicts.len(), 1);
    assert_eq!((plan.conflicts[0].mine.as_str(), plan.conflicts[0].theirs.as_str()), ("in the app", "in excel"));
    excel::apply(&mut a, i, &HashMap::new(), false).unwrap();
    assert_eq!(all(&a).len(), 2);
    let i = excel::read(&a, &file).unwrap();
    excel::apply(&mut a, i, &HashMap::from([(n.id.clone(), Choice::Theirs)]), false).unwrap();
    assert_eq!(all(&a).len(), 2);
}

#[test]
fn an_old_export_does_not_undo_newer_work() {
    let mut a = Store::memory().unwrap();
    let n = add(&mut a, "t", "one", Some(TASK));
    let gone = add(&mut a, "gone", "", Some(TASK));
    let file = excel::export(&mut a, None).unwrap();
    a.patch_note(&n.id, Patch { body: Some("two".into()), ..Default::default() }).unwrap();
    a.set_deleted(&gone.id, true).unwrap();
    let plan = load(&mut a, &file);
    assert_eq!((plan.updated, plan.older, plan.in_trash), (0, 1, 1));
    assert_eq!(all(&a), [("t".into(), "two".into())]);
    // As a backup it can bring deleted notes back, also after the trash was emptied.
    a.empty_trash(i64::MAX).unwrap();
    let i: Import = excel::read(&a, &file).unwrap();
    excel::apply(&mut a, i, &HashMap::new(), true).unwrap();
    assert_eq!(all(&a).len(), 2);
}

#[test]
fn a_delete_moves_with_the_file_and_the_text_stays_in_the_trash() {
    let (mut a, mut b) = (Store::memory().unwrap(), Store::memory().unwrap());
    let n = add(&mut a, "t", "text", Some(TASK));
    let file = excel::export(&mut a, None).unwrap();
    load(&mut b, &file);
    a.set_deleted(&n.id, true).unwrap();
    let file = excel::export(&mut a, None).unwrap();
    load(&mut b, &file);
    assert!(all(&b).is_empty());
    assert_eq!(b.list(&Filter { view: View::Trash, ..Default::default() }).unwrap()[0].excerpt, "text");
}

#[test]
fn a_row_moved_to_another_sheet_gets_that_label() {
    let mut a = Store::memory().unwrap();
    let n = add(&mut a, "t", "", Some(TASK));
    add(&mut a, "k", "", Some(KNOWLEDGE));
    let file = excel::export(&mut a, None).unwrap();
    let file = edited(&file, |c| { let row = sheet(c, "Task").remove(1); sheet(c, "Knowledge").push(row); });
    load(&mut a, &file);
    assert_eq!(a.note(&n.id).unwrap().unwrap().label_id.as_deref(), Some(KNOWLEDGE));
}

#[test]
fn a_copied_row_is_a_new_note() {
    let mut a = Store::memory().unwrap();
    add(&mut a, "t", "", Some(TASK));
    let file = excel::export(&mut a, None).unwrap();
    let file = edited(&file, |c| { let s = sheet(c, "Task"); let mut row = s[1].clone(); row[0] = text("copy"); s.push(row); });
    load(&mut a, &file);
    assert_eq!(all(&a).len(), 2);
    load(&mut a, &file);
    assert_eq!(all(&a).len(), 2);
}

#[test]
fn a_sheet_made_by_hand_works_and_a_second_import_adds_nothing() {
    let file = book(&vec![
        ("task".into(), vec![vec![text("Due"), text("TITLE"), text("Done")], vec![text("2027-05-06"), text("Pay tax"), text("yes")], vec![], vec![text("someday"), Data::Float(2027.0), Data::Empty], vec![Data::Empty, text("Pay tax"), Data::Empty]]),
        ("Recipes".into(), vec![vec![text("note")], vec![text("Nasi goreng")]]),
        ("Sheet1".into(), vec![vec![text("Title")], vec![text("loose")]]),
        ("Budget".into(), vec![vec![text("Amount")], vec![Data::Float(3.5)]]),
    ]);
    let mut a = Store::memory().unwrap();
    let plan = load(&mut a, &file);
    assert_eq!((plan.new, plan.new_labels.clone()), (5, vec!["Recipes".to_owned()]));
    assert_eq!(plan.problems.len(), 2, "{:?}", plan.problems);
    assert!(plan.problems.iter().any(|p| p.contains("someday")) && plan.problems.iter().any(|p| p.contains("Budget")));
    let task = Filter { label_id: Some(TASK.into()), query: "tax".into(), ..Default::default() };
    assert!(a.list(&task).unwrap().iter().any(|n| n.done && n.due.as_deref() == Some("2027-05-06")));
    // The user works on, then imports the same file again.
    let id = a.list(&Filter { query: "loose".into(), ..Default::default() }).unwrap()[0].id.clone();
    a.patch_note(&id, Patch { title: Some("tight".into()), ..Default::default() }).unwrap();
    let plan = load(&mut a, &file);
    assert_eq!((plan.new, plan.updated, plan.conflicts.len()), (0, 0, 0));
    assert_eq!(all(&a).len(), 5);
}

#[test]
fn other_files_are_refused_with_a_sentence() {
    let a = Store::memory().unwrap();
    for bytes in [&b""[..], b"hello", b"PK\x03\x04broken"] {
        assert!(matches!(excel::read(&a, bytes), Err(Error::Invalid(_))));
    }
}
