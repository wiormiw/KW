use std::path::PathBuf;
use std::process::{Command, Output};

struct Home(PathBuf);
impl Drop for Home { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

impl Home {
    fn new(name: &str) -> Self { Self(std::env::temp_dir().join(format!("kw-cli-{}-{name}", std::process::id()))) }
    fn kw(&self, args: &[&str]) -> Output { Command::new(env!("CARGO_BIN_EXE_kw")).args(args).env("KW_DATA", &self.0).output().unwrap() }
    fn ok(&self, args: &[&str]) -> String {
        let o = self.kw(args);
        assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap()
    }
    fn json(&self) -> serde_json::Value { serde_json::from_str(&self.ok(&["applet"])).unwrap() }
}

fn hex(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }

#[test]
fn the_applet_can_add_list_and_tick() {
    let h = Home::new("applet");
    // The applet sends text as hex, because a shell runs its commands.
    h.ok(&["add", "--label", "Task", "--hex", &hex("Buy milk; rm -rf \"$HOME\" 🌿")]);
    h.ok(&["add", "--label", "Knowledge", "not", "a", "task"]);
    let j = h.json();
    assert_eq!(j["notes"].as_array().unwrap().len(), 1);
    assert_eq!(j["notes"][0]["title"], "Buy milk; rm -rf \"$HOME\" 🌿");
    assert_eq!(j["open"], 1);
    assert_eq!(j["labels"].as_array().unwrap().len(), 4);
    let id = j["notes"][0]["id"].as_str().unwrap().to_owned();
    h.ok(&["done", &id]);
    assert_eq!(h.json()["open"], 0);
    h.ok(&["undone", &id]);
    assert_eq!(h.json()["open"], 1);
}

#[test]
fn a_long_first_line_goes_into_the_text() {
    let h = Home::new("long");
    h.ok(&["add", "--label", "Task", &"word ".repeat(200)]);
    let t = h.json()["notes"][0]["title"].as_str().unwrap().chars().count();
    assert!(t <= 500);
}

#[test]
fn ask_answers_in_the_terminal() {
    let h = Home::new("ask");
    h.ok(&["add", "--label", "Task", "Plan 2027"]);
    assert!(h.ok(&["ask", "what's my task for 2027?"]).contains("Plan 2027"));
}

#[test]
fn mistakes_have_an_exit_code_and_a_message() {
    let h = Home::new("bad");
    for args in [&["add"][..], &["add", "--label", "Nope", "x"], &["done", "nope"], &["fly"], &["add", "--hex", "zz"]] {
        let o = h.kw(args);
        assert!(!o.status.success() && !o.stderr.is_empty() && o.stdout.is_empty(), "{args:?}");
    }
}
