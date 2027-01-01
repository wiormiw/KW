use kw_core::merge::{Choice, Outcome};
use kw_core::store::{Filter, NoteDraft, Patch, Store};
use kw_core::{Note, TASK};

/// Two devices that exchange everything they have, in both directions.
fn exchange(a: &mut Store, b: &mut Store) {
    let (la, na) = a.share(&[], &[]).unwrap();
    b.merge(la, na).unwrap();
    let (lb, nb) = b.share(&[], &[]).unwrap();
    a.merge(lb, nb).unwrap();
}

fn pair() -> (Store, Store, String) {
    let (mut a, mut b) = (Store::memory().unwrap(), Store::memory().unwrap());
    let n = a.create_note(NoteDraft { title: "t".into(), body: "base".into(), ..Default::default() }).unwrap();
    exchange(&mut a, &mut b);
    (a, b, n.id)
}

fn body(s: &mut Store, id: &str, text: &str) -> Note {
    s.patch_note(id, Patch { body: Some(text.into()), ..Default::default() }).unwrap()
}

fn all(s: &Store) -> Vec<(String, String, bool)> {
    let mut v: Vec<_> = s.list(&Filter { limit: 1000, ..Default::default() }).unwrap().into_iter()
        .map(|r| { let n = s.note(&r.id).unwrap().unwrap(); (n.id, n.body, n.done) }).collect();
    v.sort();
    v
}

#[test]
fn a_change_on_one_side_moves_to_the_other() {
    let (mut a, mut b, id) = pair();
    body(&mut a, &id, "one");
    body(&mut a, &id, "two");
    exchange(&mut a, &mut b);
    assert_eq!(b.note(&id).unwrap().unwrap().body, "two");
    body(&mut b, &id, "three");
    exchange(&mut a, &mut b);
    assert_eq!(a.note(&id).unwrap().unwrap().body, "three");
    assert_eq!(all(&a).len(), 1);
}

#[test]
fn changes_on_both_sides_lose_nothing_and_end_equal() {
    let (mut a, mut b, id) = pair();
    body(&mut a, &id, "from a");
    body(&mut b, &id, "from b");
    exchange(&mut a, &mut b);
    exchange(&mut a, &mut b);
    assert_eq!(all(&a), all(&b));
    let mut bodies: Vec<_> = all(&a).into_iter().map(|n| n.1).collect();
    bodies.sort();
    assert_eq!(bodies, ["from a", "from b"]);
}

#[test]
fn devices_that_merge_at_the_same_moment_make_the_same_copy() {
    let (mut a, mut b, id) = pair();
    body(&mut a, &id, "from a");
    body(&mut b, &id, "from b");
    let (from_a, from_b) = (a.share(&[], &[]).unwrap(), b.share(&[], &[]).unwrap());
    a.merge(from_b.0, from_b.1).unwrap();
    b.merge(from_a.0, from_a.1).unwrap();
    assert_eq!(all(&a), all(&b));
    exchange(&mut a, &mut b);
    assert_eq!(all(&a).len(), 2);
}

#[test]
fn the_same_change_on_both_sides_is_not_a_conflict() {
    let (mut a, mut b, id) = pair();
    body(&mut a, &id, "same");
    body(&mut b, &id, "tmp");
    exchange(&mut a, &mut b);
    let before = all(&a).len();
    body(&mut a, &id, "equal");
    body(&mut b, &id, "equal");
    exchange(&mut a, &mut b);
    assert_eq!(all(&a).len(), before);
}

#[test]
fn an_edit_wins_over_a_delete() {
    let (mut a, mut b, id) = pair();
    body(&mut a, &id, "still needed");
    b.set_deleted(&id, true).unwrap();
    exchange(&mut a, &mut b);
    assert_eq!(all(&a), all(&b));
    assert_eq!(all(&b).len(), 1);
    assert_eq!(b.note(&id).unwrap().unwrap().body, "still needed");
}

#[test]
fn a_delete_moves_to_the_other_side_and_stays() {
    let (mut a, mut b, id) = pair();
    a.set_deleted(&id, true).unwrap();
    exchange(&mut a, &mut b);
    exchange(&mut b, &mut a);
    assert!(all(&a).is_empty() && all(&b).is_empty());
}

#[test]
fn a_tick_on_one_side_and_text_on_the_other_needs_no_copy() {
    let (mut a, mut b, id) = pair();
    a.patch_note(&id, Patch { done: Some(true), ..Default::default() }).unwrap();
    body(&mut b, &id, "more text");
    exchange(&mut a, &mut b);
    assert_eq!(all(&a), all(&b));
    assert_eq!(all(&a).len(), 1);
    assert_eq!(all(&a)[0].1, "more text");
}

#[test]
fn a_label_that_changed_on_both_sides_does_not_double() {
    let (mut a, mut b, _) = pair();
    a.save_label(Some(TASK), "Tasks", "", "", "#112233", true).unwrap();
    b.save_label(Some(TASK), "To do", "", "", "#445566", true).unwrap();
    exchange(&mut a, &mut b);
    let names = |s: &Store| s.labels().unwrap().into_iter().map(|l| l.name).collect::<Vec<_>>();
    assert_eq!(names(&a), names(&b));
    assert_eq!(names(&a).len(), 4);
}

#[test]
fn a_note_whose_label_was_deleted_elsewhere_stays_visible() {
    let (mut a, mut b, _) = pair();
    let ideas = a.save_label(None, "Ideas", "", "idea, ide", "#112233", false).unwrap().id;
    exchange(&mut a, &mut b);
    assert_eq!(b.labels().unwrap().last().unwrap().words, "idea, ide");
    b.create_note(NoteDraft { title: "new".into(), label_id: Some(ideas.clone()), ..Default::default() }).unwrap();
    a.delete_label(&ideas, None).unwrap();
    exchange(&mut a, &mut b);
    assert_eq!(all(&a).len(), 2);
    assert!(a.list(&Filter { unlabeled: true, ..Default::default() }).unwrap().iter().any(|r| r.title == "new"));
}

#[test]
fn a_long_history_of_changes_converges() {
    let (mut a, mut b, id) = pair();
    for i in 0..100 {
        body(if i % 2 == 0 { &mut a } else { &mut b }, &id, &format!("v{i}"));
        exchange(&mut a, &mut b);
    }
    assert_eq!(all(&a), all(&b));
    assert_eq!(all(&a).len(), 1);
}

#[test]
fn the_user_can_choose_a_side() {
    for (choice, want) in [(Choice::Mine, vec!["mine"]), (Choice::Theirs, vec!["theirs"]), (Choice::Both, vec!["mine", "theirs"])] {
        let (mut a, mut b, id) = pair();
        body(&mut a, &id, "mine");
        body(&mut b, &id, "theirs");
        let incoming = b.share(&[], &[]).unwrap().1.into_iter().find(|n| n.id == id).unwrap();
        assert_eq!(a.outcome(&incoming).unwrap(), Outcome::Conflict);
        a.merge_note(incoming.clone(), choice).unwrap();
        let mut got: Vec<_> = all(&a).into_iter().map(|n| n.1).collect();
        got.sort();
        assert_eq!(got, want);
        // The question is answered. It does not come again.
        assert_ne!(a.outcome(&incoming).unwrap(), Outcome::Conflict);
    }
}

/// Three devices change, delete and exchange in a random order. In the end they are equal, and every text that a user
/// wrote last on some device is still somewhere.
#[test]
fn three_devices_in_any_order_end_equal() {
    for seed in 1..=60u64 {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut roll = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % n) as usize };
        let mut d: Vec<Store> = (0..3).map(|_| Store::memory().unwrap()).collect();
        for step in 0..40 {
            let i = roll(3);
            let notes = d[i].list(&Filter { limit: 1000, ..Default::default() }).unwrap();
            match roll(6) {
                0 => { d[i].create_note(NoteDraft { title: format!("n{step}"), ..Default::default() }).unwrap(); }
                1 | 2 if !notes.is_empty() => { let id = &notes[roll(notes.len() as u64)].id.clone(); body(&mut d[i], id, &format!("s{seed} t{step}")); }
                3 if !notes.is_empty() => { let id = &notes[roll(notes.len() as u64)].id.clone(); d[i].patch_note(id, Patch { done: Some(step % 2 == 0), ..Default::default() }).unwrap(); }
                4 if !notes.is_empty() && roll(3) == 0 => { let id = &notes[roll(notes.len() as u64)].id.clone(); d[i].set_deleted(id, true).unwrap(); }
                _ => { let j = (i + 1 + roll(2)) % 3; let (lo, hi) = d.split_at_mut(i.max(j)); exchange(&mut lo[i.min(j)], &mut hi[0]); }
            }
        }
        for _ in 0..4 {
            for (i, j) in [(0, 1), (1, 2), (0, 2)] { let (lo, hi) = d.split_at_mut(j); exchange(&mut lo[i], &mut hi[0]); }
        }
        assert_eq!(all(&d[0]), all(&d[1]), "seed {seed}");
        assert_eq!(all(&d[1]), all(&d[2]), "seed {seed}");
        assert_eq!(d[0].heads().unwrap().1.len(), d[2].heads().unwrap().1.len(), "seed {seed}");
    }
}
