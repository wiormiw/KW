use kw_core::store::{Garden, NoteDraft, Patch, Store};
use kw_core::{Note, TASK};

fn task(s: &mut Store, title: &str) -> Note {
    s.create_note(NoteDraft { title: title.into(), label_id: Some(TASK.into()), ..Default::default() }).unwrap()
}
fn tick(s: &mut Store, id: &str, done: bool) {
    s.patch_note(id, Patch { done: Some(done), ..Default::default() }).unwrap();
}
fn days(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    rows.iter().map(|(d, n)| ((*d).into(), (*n).into())).collect()
}
fn flowers(g: &Garden) -> Vec<u32> {
    g.week.iter().map(|d| d.flowers).collect()
}
const TODAY: &str = "2027-03-02";

#[test]
fn a_finished_note_is_one_flower_until_it_is_open_again() {
    let mut s = Store::memory().unwrap();
    let n = task(&mut s, "a");
    let today = s.today().unwrap();
    assert_eq!((s.garden(&today).unwrap().week[6].wrote, s.garden(&today).unwrap().total), (true, 0));
    tick(&mut s, &n.id, true);
    assert_eq!((flowers(&s.garden(&today).unwrap()), s.garden(&today).unwrap().total), (vec![0, 0, 0, 0, 0, 0, 1], 1));
    tick(&mut s, &n.id, false);
    assert_eq!(s.garden(&today).unwrap().total, 0);
}

#[test]
fn a_note_blooms_only_once_on_its_first_day() {
    let mut s = Store::memory().unwrap();
    let n = task(&mut s, "a");
    tick(&mut s, &n.id, true);
    s.add_days(&days(&[("2027-02-27", &n.id), ("2027-03-01", &n.id)])).unwrap();
    // The real day of the test may be earlier than these, so only these days are compared.
    let g = s.garden(TODAY).unwrap();
    assert!(g.week.iter().map(|d| d.flowers).sum::<u32>() <= 1);
    assert_eq!(g.week[5].flowers, 0);
}

#[test]
fn the_streak_counts_days_in_a_row_over_a_month_end_and_today_may_still_be_empty() {
    let s = Store::memory().unwrap();
    assert_eq!(s.garden(TODAY).unwrap().streak, 0);
    s.add_days(&days(&[("2027-02-25", ""), ("2027-02-27", ""), ("2027-02-28", ""), ("2027-03-01", "")])).unwrap();
    assert_eq!(s.garden(TODAY).unwrap().streak, 3);
    s.add_days(&days(&[(TODAY, "")])).unwrap();
    assert_eq!(s.garden(TODAY).unwrap().streak, 4);
    assert_eq!(s.garden("2027-03-04").unwrap().streak, 0);
    let week: Vec<_> = s.garden(TODAY).unwrap().week.into_iter().map(|d| (d.day, d.wrote)).collect();
    assert_eq!(week[0], ("2027-02-24".into(), false));
    assert_eq!(week[1], ("2027-02-25".into(), true));
}

#[test]
fn damaged_days_from_another_device_are_ignored() {
    let s = Store::memory().unwrap();
    s.add_days(&days(&[("2027-02-30", ""), ("x", ""), ("2027-03-01", "not an id"), ("2027-03-01", "")])).unwrap();
    assert_eq!(s.days().unwrap(), days(&[("2027-03-01", "")]));
}

#[test]
fn a_database_from_before_gets_its_days_from_the_notes() {
    let dir = std::env::temp_dir().join(format!("kw-{}", uuid::Uuid::now_v7()));
    let path = dir.join("kw.db");
    let mut s = Store::open(&path).unwrap();
    let n = task(&mut s, "a");
    tick(&mut s, &n.id, true);
    let before = s.days().unwrap();
    drop(s);
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("DROP TABLE days; ALTER TABLE notes DROP COLUMN rich; ALTER TABLE labels DROP COLUMN words; PRAGMA user_version=1;").unwrap();
    drop(db);
    assert_eq!(Store::open(&path).unwrap().days().unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}
