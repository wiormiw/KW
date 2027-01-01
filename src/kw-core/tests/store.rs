use kw_core::store::{Filter, NoteDraft, Patch, Store, View};
use kw_core::{Error, GOALS, KNOWLEDGE, SLICE_OF_LIFE, TASK};

fn store() -> Store {
    Store::memory().unwrap()
}

fn draft(title: &str, body: &str, label: Option<&str>) -> NoteDraft {
    NoteDraft { title: title.into(), body: body.into(), label_id: label.map(Into::into), ..Default::default() }
}

fn titles(s: &Store, f: Filter) -> Vec<String> {
    s.list(&f).unwrap().into_iter().map(|r| r.title).collect()
}

fn search(s: &Store, q: &str) -> Vec<String> {
    titles(s, Filter { query: q.into(), ..Default::default() })
}

#[test]
fn a_new_database_has_the_four_labels_in_order() {
    let names: Vec<_> = store().labels().unwrap().into_iter().map(|l| l.name).collect();
    assert_eq!(names, ["Knowledge", "Slice of Life", "Task", "Goals"]);
}

#[test]
fn an_empty_note_is_refused() {
    let mut s = store();
    assert!(matches!(s.create_note(draft("  ", "\n", None)), Err(Error::Invalid(_))));
}

#[test]
fn an_impossible_due_date_is_refused() {
    let mut s = store();
    let d = NoteDraft { due: Some("2027-02-30".into()), ..draft("a", "", Some(TASK)) };
    assert!(matches!(s.create_note(d), Err(Error::Invalid(_))));
}

#[test]
fn line_ends_are_normalized_and_control_characters_are_dropped() {
    let mut s = store();
    let n = s.create_note(draft("a", "one\r\ntwo\u{0}\tthree\u{b}", None)).unwrap();
    assert_eq!(n.body, "one\ntwo\tthree");
}

#[test]
fn a_patch_changes_only_its_own_fields() {
    let mut s = store();
    let n = s.create_note(draft("a", "body", Some(TASK))).unwrap();
    let n = s.patch_note(&n.id, Patch { done: Some(true), ..Default::default() }).unwrap();
    assert!(n.done);
    assert_eq!((n.title.as_str(), n.body.as_str(), n.label_id.as_deref()), ("a", "body", Some(TASK)));
}

#[test]
fn a_patch_that_changes_nothing_keeps_the_revision() {
    let mut s = store();
    let n = s.create_note(draft("a", "body", None)).unwrap();
    let again = s.patch_note(&n.id, Patch { title: Some("a".into()), ..Default::default() }).unwrap();
    assert_eq!((n.rev, n.updated_at), (again.rev, again.updated_at));
}

#[test]
fn text_that_changed_under_an_open_editor_is_kept_as_a_copy() {
    let mut s = store();
    let n = s.create_note(draft("a", "old", None)).unwrap();
    // A sync writes while the editor still shows "old".
    s.patch_note(&n.id, Patch { body: Some("from the phone".into()), ..Default::default() }).unwrap();
    let saved = s
        .patch_note(&n.id, Patch { body: Some("from the editor".into()), seen_body: Some("old".into()), ..Default::default() })
        .unwrap();
    assert_eq!(saved.body, "from the editor");
    assert_eq!(search(&s, "phone").len(), 1);
}

#[test]
fn search_finds_prefixes_in_title_and_body_and_survives_operators() {
    let mut s = store();
    s.create_note(draft("Belajar Rust", "ownership", None)).unwrap();
    s.create_note(draft("Groceries", "rusty nails", None)).unwrap();
    assert_eq!(search(&s, "rus").len(), 2);
    assert_eq!(search(&s, "belajar owner"), ["Belajar Rust"]);
    for odd in ["\"", "a OR", "(", "*", "NEAR(", "-", "title:", "'; drop table notes"] {
        s.list(&Filter { query: odd.into(), ..Default::default() }).unwrap();
    }
}

#[test]
fn search_finds_text_in_the_middle_of_a_word() {
    let mut s = store();
    s.create_note(draft("勉強する日本語", "", None)).unwrap();
    s.create_note(draft("100% done", "", None)).unwrap();
    assert_eq!(search(&s, "日本").len(), 1);
    assert_eq!(search(&s, "0%"), ["100% done"]);
}

#[test]
fn a_changed_note_is_found_by_its_new_text_only() {
    let mut s = store();
    let n = s.create_note(draft("alpha", "", None)).unwrap();
    s.patch_note(&n.id, Patch { title: Some("beta".into()), ..Default::default() }).unwrap();
    assert!(search(&s, "alpha").is_empty());
    assert_eq!(search(&s, "beta").len(), 1);
}

#[test]
fn pinned_notes_come_first_and_open_tasks_come_by_due_date() {
    let mut s = store();
    let due = |t: &str, d: Option<&str>| NoteDraft { due: d.map(Into::into), ..draft(t, "", Some(TASK)) };
    s.create_note(due("none", None)).unwrap();
    s.create_note(due("late", Some("2027-05-01"))).unwrap();
    s.create_note(due("soon", Some("2027-01-02"))).unwrap();
    let done = s.create_note(due("done", Some("2027-01-01"))).unwrap();
    s.patch_note(&done.id, Patch { done: Some(true), ..Default::default() }).unwrap();
    let pin = s.create_note(due("pin", None)).unwrap();
    s.patch_note(&pin.id, Patch { pinned: Some(true), ..Default::default() }).unwrap();
    let f = Filter { label_id: Some(TASK.into()), ..Default::default() };
    assert_eq!(titles(&s, f), ["pin", "soon", "late", "none", "done"]);
}

#[test]
fn a_deleted_note_goes_to_the_trash_and_comes_back() {
    let mut s = store();
    let n = s.create_note(draft("a", "", None)).unwrap();
    s.set_deleted(&n.id, true).unwrap();
    assert!(titles(&s, Filter::default()).is_empty());
    assert_eq!(titles(&s, Filter { view: View::Trash, ..Default::default() }), ["a"]);
    s.set_deleted(&n.id, false).unwrap();
    assert_eq!(titles(&s, Filter::default()), ["a"]);
}

#[test]
fn emptying_the_trash_removes_the_text_but_keeps_the_tombstone() {
    let mut s = store();
    let n = s.create_note(draft("secret", "text", None)).unwrap();
    s.set_deleted(&n.id, true).unwrap();
    s.empty_trash(i64::MAX).unwrap();
    assert!(titles(&s, Filter { view: View::Trash, ..Default::default() }).is_empty());
    let n = s.note(&n.id).unwrap().unwrap();
    assert!(n.deleted && n.title.is_empty() && n.body.is_empty());
}

#[test]
fn two_labels_cannot_have_the_same_name() {
    let mut s = store();
    assert!(matches!(s.save_label(None, " task ", "", "", "#112233", false), Err(Error::Invalid(_))));
    assert!(matches!(s.save_label(None, "", "", "", "#112233", false), Err(Error::Invalid(_))));
    assert!(matches!(s.save_label(None, "Ideas", "", "", "red;", false), Err(Error::Invalid(_))));
    // Its own name is fine.
    s.save_label(Some(TASK), "TASK", "changed", "", "#112233", true).unwrap();
}

#[test]
fn deleting_a_label_moves_its_notes() {
    let mut s = store();
    let [a, b] = ["Ideas", "Books"].map(|n| s.save_label(None, n, "", "", "#112233", false).unwrap().id);
    let n = s.create_note(draft("a", "", Some(&a))).unwrap();
    s.delete_label(&a, Some(&b)).unwrap();
    assert_eq!(s.note(&n.id).unwrap().unwrap().label_id.as_deref(), Some(b.as_str()));
    assert_eq!(s.labels().unwrap().len(), 5);
    s.delete_label(&b, None).unwrap();
    assert_eq!(s.note(&n.id).unwrap().unwrap().label_id, None);
}

#[test]
fn the_labels_that_come_with_kw_cannot_be_deleted() {
    let mut s = store();
    for id in [KNOWLEDGE, SLICE_OF_LIFE, TASK, GOALS] {
        assert!(matches!(s.delete_label(id, None), Err(Error::Invalid(_))));
    }
    // Also not by a file or a device that says so.
    let mut l = s.labels().unwrap().remove(0);
    (l.deleted, l.parents, l.rev) = (true, vec![l.rev.clone()], "x".into());
    s.merge(vec![l], vec![]).unwrap();
    assert_eq!(s.labels().unwrap().len(), 4);
}

#[test]
fn a_word_belongs_to_one_label_only() {
    let mut s = store();
    let words = |s: &Store, id: &str| s.labels().unwrap().into_iter().find(|l| l.id == id).unwrap().words;
    let refused = |r: kw_core::Result<kw_core::Label>| matches!(r, Err(Error::Invalid(m)) if m.contains("Goals"));
    // The worry of the owner: Slice of Life that answers to "goal". Also in capitals, as a plural, and as a name.
    for w in ["goal", "GOALS", "receh, tujuan"] {
        assert!(refused(s.save_label(Some(SLICE_OF_LIFE), "Slice of Life", "", w, "#112233", false)), "{w}");
    }
    assert!(refused(s.save_label(None, "Target", "", "", "#112233", false)));
    s.save_label(Some(SLICE_OF_LIFE), "Slice of Life", "", " Diary,  to-do!, diary,, ", "#112233", false).unwrap();
    assert_eq!(words(&s, SLICE_OF_LIFE), "diary, to do");
    // A word that was given back is free again.
    s.save_label(Some(GOALS), "Goals", "", "", "#112233", true).unwrap();
    s.save_label(None, "Target", "", "tujuan", "#112233", false).unwrap();
    assert!(matches!(s.save_label(None, "Long", "", &"a".repeat(301), "#112233", false), Err(Error::Invalid(_))));
}

#[test]
fn an_old_label_gets_its_words_and_comes_back_if_it_was_deleted() {
    let dir = std::env::temp_dir().join(format!("kw-{}", uuid::Uuid::now_v7()));
    let path = dir.join("kw.db");
    let fresh = Store::open(&path).unwrap().labels().unwrap();
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("DROP TABLE days; ALTER TABLE notes DROP COLUMN rich; ALTER TABLE labels DROP COLUMN words; UPDATE labels SET deleted=1 WHERE name='Task'; PRAGMA user_version=1;").unwrap();
    drop(db);
    // The same revisions too, so a new phone and an updated PC agree.
    assert_eq!(Store::open(&path).unwrap().labels().unwrap(), fresh);
    assert!(fresh.iter().any(|l| l.words.contains("tugas")));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn labels_keep_the_order_that_the_user_gave() {
    let mut s = store();
    s.order_labels(&[GOALS.into(), TASK.into()]).unwrap();
    let names: Vec<_> = s.labels().unwrap().into_iter().map(|l| l.name).collect();
    assert_eq!(names, ["Goals", "Task", "Knowledge", "Slice of Life"]);
}

#[test]
fn a_file_from_a_newer_version_is_refused_and_a_second_open_works() {
    let dir = std::env::temp_dir().join(format!("kw-{}", uuid::Uuid::now_v7()));
    let path = dir.join("kw.db");
    let mut a = Store::open(&path).unwrap();
    let b = Store::open(&path).unwrap();
    a.create_note(draft("shared", "", None)).unwrap();
    assert_eq!(titles(&b, Filter::default()), ["shared"]);
    drop((a, b));
    rusqlite::Connection::open(&path).unwrap().pragma_update(None, "user_version", 999).unwrap();
    assert!(matches!(Store::open(&path), Err(Error::Invalid(_))));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_backup_is_a_complete_database() {
    let dir = std::env::temp_dir().join(format!("kw-{}", uuid::Uuid::now_v7()));
    let mut s = Store::open(&dir.join("kw.db")).unwrap();
    s.create_note(draft("safe", "", None)).unwrap();
    let copy = s.backup(&dir.join("backups")).unwrap();
    assert_eq!(titles(&Store::open(&copy).unwrap(), Filter::default()), ["safe"]);
    for _ in 0..12 {
        s.backup(&dir.join("backups")).unwrap();
    }
    assert_eq!(std::fs::read_dir(dir.join("backups")).unwrap().filter(|f| f.as_ref().unwrap().path().extension().is_some_and(|e| e == "db")).count(), 10);
    std::fs::remove_dir_all(dir).unwrap();
}

/// The editor keeps the title as it was typed. KW stores it without the space at the end.
#[test]
fn a_pause_while_typing_makes_no_copy() {
    let mut s = Store::memory().unwrap();
    let n = s.create_note(NoteDraft { title: "Keys ".into(), body: "a\u{b}".into(), ..Default::default() }).unwrap();
    let typed = |from: &str, to: &str| Patch { seen_title: Some(from.into()), title: Some(to.into()), ..Default::default() };
    s.patch_note(&n.id, typed("Keys ", "Keys and ")).unwrap();
    s.patch_note(&n.id, typed("Keys and ", "Keys and Password?")).unwrap();
    s.patch_note(&n.id, Patch { seen_body: Some("a\u{b}".into()), body: Some("ab".into()), ..Default::default() }).unwrap();
    assert_eq!(s.list(&Filter::default()).unwrap().len(), 1);

    // A real change from elsewhere still keeps both.
    s.patch_note(&n.id, typed("Keys", "Passwords")).unwrap();
    assert_eq!(s.list(&Filter::default()).unwrap().len(), 2);
}
