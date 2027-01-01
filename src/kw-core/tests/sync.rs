use kw_core::store::{Filter, NoteDraft, Store};
use kw_core::sync::{self, Peer};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

struct Pc { path: PathBuf, port: u16, dir: PathBuf }
impl Drop for Pc { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }

fn pc() -> Pc {
    let dir = std::env::temp_dir().join(format!("kw-{}", uuid::Uuid::now_v7()));
    let path = dir.join("kw.db");
    Store::open(&path).unwrap();
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let p = path.clone();
    std::thread::spawn(move || sync::accept_loop(&l, &p, &|| {}));
    Pc { path, port, dir }
}

fn paired(pc: &Pc) -> (Store, Peer) {
    let link = sync::invite(&Store::open(&pc.path).unwrap(), "PC", &["127.0.0.1".into()], pc.port).unwrap();
    let phone = Store::memory().unwrap();
    let peer = sync::accept_invite(&phone, &link).unwrap();
    (phone, peer)
}

fn add(s: &mut Store, t: &str) { s.create_note(NoteDraft { title: t.into(), ..Default::default() }).unwrap(); }

fn titles(s: &Store) -> Vec<String> {
    let mut v: Vec<_> = s.list(&Filter::default()).unwrap().into_iter().map(|r| r.title).collect();
    v.sort();
    v
}

#[test]
fn a_phone_and_a_pc_exchange_notes_over_tcp() {
    let pc = pc();
    let (mut phone, peer) = paired(&pc);
    let mut desk = Store::open(&pc.path).unwrap();
    add(&mut phone, "from the phone");
    add(&mut desk, "from the pc");
    phone.add_days(&[("2026-12-30".into(), String::new())]).unwrap();
    desk.add_days(&[("2026-12-31".into(), String::new())]).unwrap();
    // Bigger than many Noise messages.
    desk.create_note(NoteDraft { title: "big".into(), body: "é".repeat(400_000), ..Default::default() }).unwrap();
    let r = sync::sync(&mut phone, &peer, "Phone").unwrap();
    assert_eq!((r.received, r.sent), (2, 1));
    assert_eq!(titles(&phone), titles(&desk));
    assert_eq!(titles(&phone).len(), 3);
    assert_eq!(phone.days().unwrap(), desk.days().unwrap());
    let r = sync::sync(&mut phone, &peer, "Phone").unwrap();
    assert_eq!((r.received, r.sent), (0, 0));
    let peers = sync::peers(&desk).unwrap();
    assert_eq!((peers.len(), peers[0].name.as_str()), (1, "Phone"));
    assert!(peers[0].last_sync.is_some());
}

#[test]
fn a_wrong_key_gets_nothing() {
    let pc = pc();
    let (mut phone, mut peer) = paired(&pc);
    add(&mut Store::open(&pc.path).unwrap(), "secret");
    peer.key = "00".repeat(32);
    assert!(sync::sync(&mut phone, &peer, "x").is_err());
    assert!(titles(&phone).is_empty());
}

#[test]
fn a_removed_device_cannot_sync() {
    let pc = pc();
    let (mut phone, peer) = paired(&pc);
    sync::sync(&mut phone, &peer, "Phone").unwrap();
    sync::forget(&Store::open(&pc.path).unwrap(), &peer.id).unwrap();
    assert!(sync::sync(&mut phone, &peer, "Phone").is_err());
}

#[test]
fn strangers_and_silent_clients_do_not_block_the_service() {
    let pc = pc();
    let (mut phone, peer) = paired(&pc);
    let _silent: Vec<_> = (0..3).map(|_| TcpStream::connect(("127.0.0.1", pc.port)).unwrap()).collect();
    let mut web = TcpStream::connect(("127.0.0.1", pc.port)).unwrap();
    web.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
    web.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut buf = vec![];
    let _ = web.read_to_end(&mut buf);
    assert!(buf.is_empty());
    add(&mut phone, "still works");
    sync::sync(&mut phone, &peer, "Phone").unwrap();
    assert_eq!(titles(&Store::open(&pc.path).unwrap()), ["still works"]);
}

#[test]
fn a_pc_that_is_off_gives_an_answer_soon() {
    let mut phone = Store::memory().unwrap();
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let link = sync::invite(&Store::memory().unwrap(), "PC", &["127.0.0.1".into()], port).unwrap();
    let peer = sync::accept_invite(&phone, &link).unwrap();
    let t = Instant::now();
    let e = sync::sync(&mut phone, &peer, "Phone").unwrap_err().to_string();
    assert!(e.contains("PC"), "{e}");
    assert!(t.elapsed() < Duration::from_secs(8));
}

#[test]
fn a_damaged_link_is_refused() {
    let s = Store::memory().unwrap();
    let good = sync::invite(&s, "My PC & co", &["10.0.0.2".into()], 47800).unwrap();
    assert_eq!(sync::accept_invite(&s, &format!(" {good}\n")).unwrap().name, "My PC & co");
    for bad in ["", "https://example.com", "kw://pair?v=1", &good.replace("key=", "key=zz"), &good.replace("v=1", "v=9")] {
        assert!(sync::accept_invite(&s, bad).is_err(), "{bad}");
    }
}
