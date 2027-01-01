use kw_core::llm::{self, Provider};
use std::io::{Read, Write};
use std::net::TcpListener;

/// A provider that gives one fixed answer and returns the request that it got.
fn provider(status: &'static str, body: &'static str) -> (Provider, std::thread::JoinHandle<String>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1/", l.local_addr().unwrap());
    let h = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_millis(300))).unwrap();
        let (mut got, mut buf) = (vec![], [0; 4096]);
        while let Ok(n) = s.read(&mut buf) { if n == 0 { break; } got.extend_from_slice(&buf[..n]); }
        write!(s, "HTTP/1.1 {status}\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        String::from_utf8_lossy(&got).into_owned()
    });
    (Provider { url, model: "m".into() }, h)
}

#[test]
fn the_answer_arrives_in_pieces() {
    let (p, h) = provider("200 OK", ": ping\n\ndata: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"Pay \"}}]}\r\n\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"tax 🌿\"}}]}\n\ndata: {\"choices\":[]}\n\ndata: [DONE]\n\n");
    let mut parts = vec![];
    llm::ask(&p, Some("k3y"), "what?", "[1] Pay tax", "2027-01-01", &mut |t| { parts.push(t.to_owned()); true }).unwrap();
    assert_eq!(parts, ["Pay ", "tax 🌿"]);
    let request = h.join().unwrap();
    assert!(request.starts_with("POST /v1/chat/completions "));
    assert!(request.to_lowercase().contains("authorization: bearer k3y"));
    assert!(request.contains("[1] Pay tax"));
}

#[test]
fn a_provider_that_ignores_streaming_works_too() {
    let (p, _h) = provider("200 OK", "{\"choices\":[{\"message\":{\"content\":\"whole\"}}]}");
    let mut all = String::new();
    llm::ask(&p, None, "q", "", "2027-01-01", &mut |t| { all.push_str(t); true }).unwrap();
    assert_eq!(all, "whole");
}

#[test]
fn errors_tell_the_user_what_to_do() {
    for (status, word) in [("401 Unauthorized", "key"), ("404 Not Found", "model"), ("429 Too Many Requests", "limit"), ("500 Oops", "500")] {
        let (p, _h) = provider(status, "{}");
        let e = llm::ask(&p, None, "q", "", "2027-01-01", &mut |_| true).unwrap_err().to_string();
        assert!(e.contains(word), "{status}: {e}");
    }
}

#[test]
fn a_key_never_goes_over_plain_http_to_another_machine() {
    for (url, ok) in [("https://api.example.com/v1", true), ("http://localhost:11434/v1", true), ("http://127.0.0.1:1/v1", true), ("http://192.168.1.5:11434/v1", true), ("http://api.example.com/v1", false), ("http://localhost.evil.com/v1", false), ("http://localhost@evil.com/v1", false), ("ftp://x", false), ("", false)] {
        assert_eq!(llm::check_url(url).is_ok(), ok, "{url}");
    }
}

#[test]
fn a_note_is_asked_for_with_the_labels_and_without_the_other_notes() {
    let (p, h) = provider("200 OK", "data: {\"choices\":[{\"delta\":{\"content\":\"Title: Omelette\"},\"finish_reason\":null}]}\n\ndata: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n");
    let labels = kw_core::store::Store::memory().unwrap().labels().unwrap();
    let mut all = String::new();
    assert!(llm::write_note(&p, None, "a japanese omelette", &labels, "2027-01-01", &mut |t| { all.push_str(t); true }).unwrap());
    assert_eq!(all, "Title: Omelette");
    let request = h.join().unwrap();
    for w in ["a japanese omelette", "2027-01-01", "Slice of Life", "Markdown"] {
        assert!(request.contains(w), "{w}");
    }
}

#[test]
fn an_answer_that_was_cut_off_says_so() {
    let (p, _h) = provider("200 OK", "data: {\"choices\":[{\"delta\":{\"content\":\"1. Beat\"},\"finish_reason\":\"length\"}]}\n\ndata: [DONE]\n\n");
    assert!(!llm::write_note(&p, None, "x", &[], "2027-01-01", &mut |_| true).unwrap());
}
