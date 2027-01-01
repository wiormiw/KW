//! `kw`: notes from the terminal, the data for the Plasma applet, and the sync service.

use kw_core::store::{Filter, NoteDraft, Patch, Store, View, desktop_dir};
use kw_core::{Error, Result, ask, sync};
use std::process::ExitCode;

const HELP: &str = "kw - your notes

  kw add [--label NAME] TEXT   write a note (the first line is the title)
  kw ask QUESTION              find the notes that answer a question
  kw done ID | undone ID       tick or untick a note
  kw applet                    what the Plasma applet shows, as JSON
  kw serve                     let your phone sync over Wi-Fi";

fn bad<T>(text: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(text.into()))
}

fn from_hex(s: &str) -> Option<String> {
    let bytes = (0..s.len()).step_by(2).map(|i| s.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok())).collect::<Option<Vec<_>>>()?;
    String::from_utf8(bytes).ok()
}

fn add(store: &mut Store, args: &[String]) -> Result<()> {
    let (mut label, mut hex, mut words) = (None, false, vec![]);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--label" => label = it.next().cloned(),
            "--hex" => hex = true,
            _ => words.push(a.as_str()),
        }
    }
    let text = if hex { from_hex(&words.concat()).ok_or_else(|| Error::Invalid("The text is not valid hex.".into()))? } else { words.join(" ") };
    let label_id = match label {
        None => None,
        Some(name) => match store.labels()?.into_iter().find(|l| l.id == name || l.name.to_lowercase() == name.to_lowercase()) {
            Some(l) => Some(l.id),
            None => return bad(format!("There is no label called {name}.")),
        },
    };
    let (title, body) = text.trim().split_once('\n').unwrap_or((text.trim(), ""));
    // A title has a limit. A long thought is a text, not a title.
    let (title, body) = if title.chars().count() > 200 { ("", text.trim()) } else { (title, body) };
    store.create_note(NoteDraft { title: title.into(), body: body.trim_start_matches('\n').into(), label_id, ..Default::default() })?;
    Ok(())
}

fn applet(store: &Store) -> Result<()> {
    let notes = store.list(&Filter { view: View::Open, limit: 50, ..Default::default() })?;
    let open: i64 = store.counts()?.iter().map(|c| c.open).sum();
    println!("{}", serde_json::json!({ "open": open, "notes": notes, "labels": store.labels()? }));
    Ok(())
}

fn run(args: &[String]) -> Result<()> {
    let path = desktop_dir().join("kw.db");
    let Some((command, rest)) = args.split_first() else {
        println!("{HELP}");
        return Ok(());
    };
    match command.as_str() {
        "help" | "-h" | "--help" => println!("{HELP}"),
        "add" => add(&mut Store::open(&path)?, rest)?,
        "applet" => applet(&Store::open(&path)?)?,
        "done" | "undone" => {
            let Some(id) = rest.first() else { return bad("Which note? Give its id.") };
            Store::open(&path)?.patch_note(id, Patch { done: Some(command == "done"), ..Default::default() })?;
        }
        "ask" => {
            let a = ask::find(&Store::open(&path)?, &rest.join(" "), &chrono::Local::now().format("%Y-%m-%d").to_string())?;
            if a.found == ask::Found::Nothing {
                println!("No notes fit this question.");
            } else if a.found == ask::Found::WholeLabel {
                println!("Nothing fits exactly. These are all your notes with the label {}:", a.label.unwrap_or_default());
            }
            for n in a.notes {
                println!("{} {}{}", if n.done { "[x]" } else { "-" }, if n.title.is_empty() { n.body.lines().next().unwrap_or_default() } else { &n.title }, n.due.map(|d| format!("  ({d})")).unwrap_or_default());
            }
        }
        "serve" => sync::serve(&path, &|| {})?,
        other => return bad(format!("kw does not know \"{other}\". Try: kw help")),
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
