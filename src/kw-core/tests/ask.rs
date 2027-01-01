use kw_core::ask::{Found, find};
use kw_core::store::{NoteDraft, Patch, Store};
use kw_core::{GOALS, KNOWLEDGE, TASK};

const TODAY: &str = "2027-01-01"; // a Friday

fn add(s: &mut Store, title: &str, body: &str, label: &str, due: Option<&str>) -> String {
    s.create_note(NoteDraft { title: title.into(), body: body.into(), label_id: Some(label.into()), due: due.map(Into::into), ..Default::default() }).unwrap().id
}

fn ask(s: &Store, q: &str) -> (Found, Vec<String>) {
    let a = find(s, q, TODAY).unwrap();
    (a.found, a.notes.into_iter().map(|n| n.title).collect())
}

fn store() -> Store {
    let mut s = Store::memory().unwrap();
    add(&mut s, "Plan 2027", "move house", TASK, None);
    add(&mut s, "Pay tax", "", TASK, Some("2027-03-31"));
    add(&mut s, "Buy milk", "", TASK, None);
    add(&mut s, "Old one", "", TASK, Some("2026-12-01"));
    add(&mut s, "Goals 2027", "run 10k", GOALS, None);
    add(&mut s, "Quit vim", "press escape, then :q!", KNOWLEDGE, None);
    s
}

#[test]
fn tasks_for_a_year_are_found_by_title_and_by_due_date() {
    let (found, titles) = ask(&store(), "what's my task for 2027?");
    assert_eq!(found, Found::Match);
    assert_eq!(titles, ["Plan 2027", "Pay tax"]);
}

#[test]
fn without_a_match_all_notes_of_the_label_are_the_answer() {
    let (found, titles) = ask(&store(), "what are my tasks for 2031");
    assert_eq!(found, Found::WholeLabel);
    assert_eq!(titles.len(), 4);
}

#[test]
fn a_label_alone_gives_its_open_notes_first() {
    let mut s = store();
    let id = add(&mut s, "Finished", "", TASK, Some("2027-01-01"));
    s.patch_note(&id, Patch { done: Some(true), ..Default::default() }).unwrap();
    let (found, titles) = ask(&s, "show my tasks");
    assert_eq!(found, Found::Match);
    assert_eq!(titles.last().unwrap(), "Finished");
    assert_eq!(ask(&s, "which tasks are done?").1, ["Finished"]);
    assert!(!ask(&s, "unfinished tasks").1.contains(&"Finished".to_owned()));
}

#[test]
fn relative_time_uses_today_in_english_and_indonesian() {
    let mut s = Store::memory().unwrap();
    for (t, d) in [("today", "2027-01-01"), ("tomorrow", "2027-01-02"), ("sunday", "2027-01-03"), ("monday", "2027-01-04"), ("later", "2027-01-31"), ("feb", "2027-02-10"), ("far", "2028-06-01")] {
        add(&mut s, t, "", TASK, Some(d));
    }
    assert_eq!(ask(&s, "tasks due today").1, ["today"]);
    assert_eq!(ask(&s, "tugas besok").1, ["tomorrow"]);
    assert_eq!(ask(&s, "tasks this week").1, ["today", "tomorrow", "sunday"]);
    assert_eq!(ask(&s, "tasks next week").1, ["monday"]);
    assert_eq!(ask(&s, "tugas bulan ini").1.len(), 5);
    assert_eq!(ask(&s, "tasks in february 2027").1, ["feb"]);
    assert_eq!(ask(&s, "tugas bulan depan").1, ["feb"]);
    assert_eq!(ask(&s, "apa tugas saya tahun depan?").1, ["far"]);
}

#[test]
fn overdue_means_open_and_before_today() {
    assert_eq!(ask(&store(), "what is overdue?").1, ["Old one"]);
}

#[test]
fn a_question_without_a_label_searches_all_notes() {
    let (found, titles) = ask(&store(), "how do I quit vim?");
    assert_eq!((found, titles[0].as_str()), (Found::Match, "Quit vim"));
}

#[test]
fn a_topic_inside_a_label_narrows_the_answer() {
    assert_eq!(ask(&store(), "my tasks about milk").1, ["Buy milk"]);
}

#[test]
fn nothing_is_nothing() {
    assert_eq!(ask(&store(), "zebra crossing").0, Found::Nothing);
    assert_eq!(ask(&store(), "???").0, Found::Nothing);
    assert_eq!(ask(&store(), "").0, Found::Nothing);
}

#[test]
fn a_label_made_by_the_user_is_understood_too() {
    let mut s = store();
    let l = s.save_label(None, "Recipes", "", "", "#112233", false).unwrap();
    add(&mut s, "Rendang", "", &l.id, None);
    assert_eq!(ask(&s, "show me a recipe").1, ["Rendang"]);
}

#[test]
fn a_label_answers_to_the_words_that_the_user_gave_it() {
    let mut s = store();
    let l = s.save_label(None, "Recipes", "", "resep, things to cook", "#112233", false).unwrap();
    add(&mut s, "Rendang", "", &l.id, None);
    assert_eq!(ask(&s, "resep apa saja?").1, ["Rendang"]);
    assert_eq!(ask(&s, "show me the things to cook").1, ["Rendang"]);
    // Without its words, "tugas" is only a word in the text.
    s.save_label(Some(TASK), "Errands", "", "", "#112233", true).unwrap();
    assert_eq!(ask(&s, "tugas").0, Found::Nothing);
    assert_eq!(ask(&s, "errands").0, Found::Match);
}
