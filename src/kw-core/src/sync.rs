//! Sync over the home network. The PC listens, the phone connects.
//!
//! The PC shows a QR code with a random 256-bit key. Both sides then use Noise (NNpsk0): it proves that both know the key,
//! and it encrypts everything. Without the key a device learns nothing, not even the name of the PC.
//!
//! Wire: `KW2\n` + 16 bytes device id, then Noise messages, each with a u16 length (big-endian).
//! One JSON message = u32 length (little-endian) + bytes, cut into Noise messages.

use crate::merge::Head;
use crate::model::{Label, Note};
use crate::store::{Store, now};
use crate::{Error, Result, invalid};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

pub const PORT: u16 = 47800;
/// Goes up when an older KW would lose something. Before 2, it dropped the formats.
const MAGIC: &[u8; 4] = b"KW2\n";
const PATTERN: &str = "Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s";
const MAX_MESSAGE: usize = 128 * 1024 * 1024;
const MAX_CLIENTS: usize = 16;
/// The whole visit. A stranger who sends one byte a minute cannot hold a place longer than this.
const VISIT: Duration = Duration::from_secs(120);
const INVITE_LIVES: i64 = 10 * 60 * 1000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Peer {
    pub id: String,
    pub key: String,
    pub name: String,
    /// Empty for a phone in the list of the PC: the PC never connects to it.
    pub hosts: Vec<String>,
    pub port: u16,
    pub created_at: i64,
    pub last_sync: Option<i64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Report {
    pub received: usize,
    pub sent: usize,
}

#[derive(Serialize, Deserialize)]
struct Hello {
    device: String,
    labels: Vec<Head>,
    notes: Vec<Head>,
}

#[derive(Serialize, Deserialize)]
struct Records {
    /// For the garden.
    days: Vec<(String, String)>,
    device: String,
    heads: Option<(Vec<Head>, Vec<Head>)>,
    labels: Vec<Label>,
    notes: Vec<Note>,
}

fn net(e: impl std::fmt::Display) -> Error {
    Error::Invalid(format!("The connection was lost during the sync. Nothing is broken; try again. ({e})"))
}

// ---- known devices

fn load(store: &Store) -> Result<Vec<Peer>> {
    Ok(store.setting("peers")?.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default())
}

fn save(store: &Store, peers: &[Peer]) -> Result<()> {
    store.set_setting("peers", Some(&serde_json::to_string(peers).map_err(|e| Error::Invalid(e.to_string()))?))
}

/// Without invitations that nobody used.
pub fn peers(store: &Store) -> Result<Vec<Peer>> {
    Ok(load(store)?.into_iter().filter(|p| p.last_sync.is_some() || !p.hosts.is_empty()).collect())
}

/// The service only opens its port when a device may come.
pub fn expects_visitors(store: &Store) -> Result<bool> {
    Ok(load(store)?.iter().any(|p| p.hosts.is_empty() && alive(p)))
}

fn alive(p: &Peer) -> bool {
    p.last_sync.is_some() || now() - p.created_at < INVITE_LIVES
}

pub fn forget(store: &Store, id: &str) -> Result<()> {
    let mut all = load(store)?;
    all.retain(|p| p.id != id);
    save(store, &all)
}

fn update(store: &Store, id: &str, change: impl FnOnce(&mut Peer)) -> Result<()> {
    let mut all = load(store)?;
    if let Some(p) = all.iter_mut().find(|p| p.id == id) {
        change(p);
        save(store, &all)?;
    }
    Ok(())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn key_bytes(hex: &str) -> Option<[u8; 32]> {
    let b: Vec<u8> = (0..hex.len()).step_by(2).map(|i| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok())).collect::<Option<_>>()?;
    b.try_into().ok()
}

/// The addresses of this machine in the home network, without the ones of containers and virtual machines.
pub fn addresses() -> Vec<String> {
    let mut all: Vec<_> = if_addrs::get_if_addrs().unwrap_or_default().into_iter()
        .filter(|i| !["docker", "br-", "veth", "virbr", "podman", "lo"].iter().any(|p| i.name.starts_with(p)))
        .filter_map(|i| match i.ip() { IpAddr::V4(ip) if ip.is_private() => Some(ip.to_string()), _ => None }).collect();
    all.dedup();
    all
}

/// Makes the text for the QR code. It works for ten minutes, until a device uses it.
pub fn invite(store: &Store, name: &str, hosts: &[String], port: u16) -> Result<String> {
    // Two random UUIDs would lose bits to their version, so four of them are hashed into the key.
    let seed: String = (0..4).map(|_| uuid::Uuid::new_v4().to_string()).collect();
    let key = { use sha2::Digest; hex(&sha2::Sha256::digest(seed.as_bytes())) };
    let peer = Peer { id: uuid::Uuid::new_v4().to_string(), key, name: "New device".into(), hosts: vec![], port, created_at: now(), last_sync: None };
    let mut all = load(store)?;
    all.retain(|p| p.last_sync.is_some() || !p.hosts.is_empty());
    let name: String = name.bytes().map(|b| if b.is_ascii_alphanumeric() { char::from(b).to_string() } else { format!("%{b:02X}") }).collect();
    let link = format!("kw://pair?v=1&id={}&key={}&hosts={}&port={port}&name={name}", peer.id, peer.key, hosts.join(","));
    all.push(peer);
    save(store, &all)?;
    Ok(link)
}

fn unescape(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(c)) => { out.push(c); i += 3; }
            (c, _) => { out.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn accept_invite(store: &Store, link: &str) -> Result<Peer> {
    let bad = || Error::Invalid("This is not a pairing code from KW. Open Settings, Sync on your PC and use the code from there.".into());
    let query = link.trim().strip_prefix("kw://pair?").ok_or_else(bad)?;
    let get = |k: &str| query.split('&').find_map(|p| p.split_once('=').filter(|p| p.0 == k).map(|p| p.1.to_owned()));
    if get("v").as_deref() != Some("1") {
        return invalid("This code comes from another version of KW. Update KW on both devices.");
    }
    let hosts: Vec<String> = get("hosts").ok_or_else(bad)?.split(',').filter(|h| h.parse::<Ipv4Addr>().is_ok()).map(Into::into).take(8).collect();
    let peer = Peer {
        id: get("id").filter(|i| uuid::Uuid::try_parse(i).is_ok()).ok_or_else(bad)?,
        key: get("key").filter(|k| key_bytes(k).is_some()).ok_or_else(bad)?,
        name: get("name").map(|n| unescape(&n).chars().take(60).collect::<String>()).filter(|n| !n.is_empty()).unwrap_or_else(|| "PC".into()),
        port: get("port").and_then(|p| p.parse().ok()).ok_or_else(bad)?,
        hosts: if hosts.is_empty() { return Err(bad()) } else { hosts },
        created_at: now(),
        last_sync: None,
    };
    let mut all = load(store)?;
    all.retain(|p| p.id != peer.id);
    all.push(peer.clone());
    save(store, &all)?;
    Ok(peer)
}

// ---- the encrypted channel

struct Channel {
    tcp: TcpStream,
    noise: snow::TransportState,
    deadline: Instant,
}

fn read_exact(tcp: &mut TcpStream, buf: &mut [u8], deadline: Instant) -> Result<()> {
    let mut done = 0;
    while done < buf.len() {
        let left = deadline.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()).ok_or_else(|| net("too slow"))?;
        tcp.set_read_timeout(Some(left.min(Duration::from_secs(20)))).map_err(net)?;
        match tcp.read(&mut buf[done..]) {
            Ok(0) => return Err(net("the other side closed it")),
            Ok(n) => done += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(net(e)),
        }
    }
    Ok(())
}

fn read_frame(tcp: &mut TcpStream, deadline: Instant) -> Result<Vec<u8>> {
    let mut len = [0; 2];
    read_exact(tcp, &mut len, deadline)?;
    let mut data = vec![0; u16::from_be_bytes(len).into()];
    read_exact(tcp, &mut data, deadline)?;
    Ok(data)
}

/// Length and data in one write, so Nagle's algorithm does not wait between them.
fn write_frame(tcp: &mut TcpStream, data: &[u8]) -> Result<()> {
    let mut all = Vec::with_capacity(data.len() + 2);
    all.extend_from_slice(&u16::try_from(data.len()).map_err(net)?.to_be_bytes());
    all.extend_from_slice(data);
    tcp.write_all(&all).map_err(net)
}

impl Channel {
    fn open(mut tcp: TcpStream, peer: &Peer, client: bool, deadline: Instant) -> Result<Self> {
        tcp.set_nodelay(true).map_err(net)?;
        tcp.set_write_timeout(Some(Duration::from_secs(20))).map_err(net)?;
        let key = key_bytes(&peer.key).ok_or_else(|| net("damaged key"))?;
        let id = uuid::Uuid::try_parse(&peer.id).map_err(net)?;
        let prologue = [&MAGIC[..], id.as_bytes()].concat();
        let builder = snow::Builder::new(PATTERN.parse().map_err(net)?).prologue(&prologue).map_err(net)?.psk(0, &key).map_err(net)?;
        let mut buf = vec![0; 1024];
        let mut noise;
        if client {
            noise = builder.build_initiator().map_err(net)?;
            tcp.write_all(&prologue).map_err(net)?;
            let n = noise.write_message(&[], &mut buf).map_err(net)?;
            write_frame(&mut tcp, &buf[..n])?;
            noise.read_message(&read_frame(&mut tcp, deadline)?, &mut buf).map_err(net)?;
        } else {
            noise = builder.build_responder().map_err(net)?;
            noise.read_message(&read_frame(&mut tcp, deadline)?, &mut buf).map_err(net)?;
            let n = noise.write_message(&[], &mut buf).map_err(net)?;
            write_frame(&mut tcp, &buf[..n])?;
        }
        Ok(Self { tcp, noise: noise.into_transport_mode().map_err(net)?, deadline })
    }

    fn send(&mut self, value: &impl Serialize) -> Result<()> {
        let json = serde_json::to_vec(value).map_err(net)?;
        if json.len() > MAX_MESSAGE {
            return invalid("There are too many notes for one sync. Move them with an Excel file first.");
        }
        let mut all = (json.len() as u32).to_le_bytes().to_vec();
        all.extend_from_slice(&json);
        let mut buf = vec![0; 65_535];
        for part in all.chunks(65_535 - 16) {
            let n = self.noise.write_message(part, &mut buf).map_err(net)?;
            write_frame(&mut self.tcp, &buf[..n])?;
        }
        Ok(())
    }

    fn receive<T: DeserializeOwned>(&mut self) -> Result<T> {
        let (mut all, mut buf) = (vec![], vec![0; 65_535]);
        loop {
            let n = self.noise.read_message(&read_frame(&mut self.tcp, self.deadline)?, &mut buf).map_err(net)?;
            all.extend_from_slice(&buf[..n]);
            let Some(len) = all.first_chunk::<4>().map(|l| u32::from_le_bytes(*l) as usize) else { continue };
            if len > MAX_MESSAGE || all.len() > len + 4 {
                return Err(net("a message with a wrong length"));
            }
            if all.len() == len + 4 {
                return serde_json::from_slice(&all[4..]).map_err(net);
            }
        }
    }
}

// ---- the phone

fn connect(peer: &Peer) -> Option<TcpStream> {
    let try_all = |hosts: &[IpAddr]| hosts.iter().find_map(|h| TcpStream::connect_timeout(&SocketAddr::new(*h, peer.port), Duration::from_millis(1500)).ok());
    let known: Vec<IpAddr> = peer.hosts.iter().filter_map(|h| h.parse().ok()).collect();
    // The router may have given the PC a new address, so ask the network where it is.
    try_all(&known[..known.len().min(2)]).or_else(|| try_all(&[search(peer)?])).or_else(|| try_all(known.get(2..)?))
}

fn search(peer: &Peer) -> Option<IpAddr> {
    let id = uuid::Uuid::try_parse(&peer.id).ok()?;
    let udp = UdpSocket::bind("0.0.0.0:0").ok()?;
    udp.set_broadcast(true).ok()?;
    udp.set_read_timeout(Some(Duration::from_millis(1200))).ok()?;
    udp.send_to(&[&b"KW1?"[..], id.as_bytes()].concat(), (Ipv4Addr::BROADCAST, peer.port)).ok()?;
    let mut buf = [0; 32];
    let (n, from) = udp.recv_from(&mut buf).ok()?;
    // A liar gets a connection, but it does not have the key.
    (buf[..n] == [&b"KW1!"[..], id.as_bytes()].concat()).then(|| from.ip())
}

pub fn sync(store: &mut Store, peer: &Peer, device: &str) -> Result<Report> {
    let Some(tcp) = connect(peer) else {
        return invalid(format!("{} does not answer. Check that KW runs there, that both devices are on the same Wi-Fi, and that its firewall lets port {} in.", peer.name, peer.port));
    };
    let host = tcp.peer_addr().map(|a| a.ip().to_string()).ok();
    let mut c = Channel::open(tcp, peer, true, Instant::now() + VISIT)
        .map_err(|_| Error::Invalid(format!("{} did not accept this device. Update KW on both devices. If that does not help, pair them again.", peer.name)))?;
    let (labels, notes) = store.heads()?;
    c.send(&Hello { device: device.into(), labels, notes })?;
    let theirs: Records = c.receive()?;
    let received = store.merge(theirs.labels, theirs.notes)?;
    store.add_days(&theirs.days)?;
    let (their_labels, their_notes) = theirs.heads.ok_or_else(|| net("an incomplete answer"))?;
    // After our merge: the PC then only takes over results and has nothing to decide.
    let (labels, notes) = store.share(&their_labels, &their_notes)?;
    let sent = labels.len() + notes.len();
    c.send(&Records { device: device.into(), heads: None, days: store.days()?, labels, notes })?;
    // Only this answer says that the PC saved it.
    let _: Report = c.receive()?;
    update(store, &peer.id, |p| {
        p.last_sync = Some(now());
        p.name = theirs.device;
        if let Some(h) = host {
            p.hosts.retain(|x| *x != h);
            p.hosts.insert(0, h);
        }
    })?;
    Ok(Report { received, sent })
}

// ---- the PC

fn visit(mut tcp: TcpStream, path: &Path, device: &str) -> Result<bool> {
    let deadline = Instant::now() + VISIT;
    let mut start = [0; 20];
    // A real device sends this at once.
    read_exact(&mut tcp, &mut start, Instant::now() + Duration::from_secs(5))?;
    let id = uuid::Uuid::from_slice(&start[4..]).map_err(net)?.to_string();
    let mut store = Store::open(path)?;
    let Some(peer) = load(&store)?.into_iter().find(|p| p.id == id && p.hosts.is_empty() && alive(p)).filter(|_| &start[..4] == MAGIC) else {
        return Err(net("an unknown device"));
    };
    let mut c = Channel::open(tcp, &peer, false, deadline)?;
    let hello: Hello = c.receive()?;
    let heads = store.heads()?;
    let (labels, notes) = store.share(&hello.labels, &hello.notes)?;
    let sent = labels.len() + notes.len();
    c.send(&Records { device: device.into(), heads: Some(heads), days: store.days()?, labels, notes })?;
    let theirs: Records = c.receive()?;
    let received = store.merge(theirs.labels, theirs.notes)?;
    store.add_days(&theirs.days)?;
    update(&store, &peer.id, |p| {
        p.last_sync = Some(now());
        p.name = hello.device.chars().take(60).collect();
    })?;
    c.send(&Report { received, sent })?;
    Ok(received > 0)
}

pub fn device_name() -> String {
    std::fs::read_to_string("/etc/hostname").ok().map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()).unwrap_or_else(|| "PC".into())
}

/// Runs until the listener has an error. Each visitor gets a thread, so a silent one does not stop the others.
pub fn accept_loop(listener: &TcpListener, path: &Path, on_change: &(dyn Fn() + Sync)) {
    let clients = Arc::new(AtomicUsize::new(0));
    let device = device_name();
    std::thread::scope(|s| {
        while let Ok((tcp, _)) = listener.accept() {
            if clients.fetch_add(1, Ordering::SeqCst) >= MAX_CLIENTS {
                clients.fetch_sub(1, Ordering::SeqCst);
                continue;
            }
            let (clients, device) = (clients.clone(), device.clone());
            s.spawn(move || {
                match visit(tcp, path, &device) {
                    Ok(true) => on_change(),
                    Ok(false) => {}
                    Err(e) => eprintln!("kw sync: {e}"),
                }
                clients.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
}

/// Tells a phone that lost the address where this PC is.
fn answer_searches(udp: &UdpSocket, path: &Path) {
    let mut buf = [0; 64];
    while let Ok((n, from)) = udp.recv_from(&mut buf) {
        let Some(id) = buf[..n].strip_prefix(b"KW1?").and_then(|i| uuid::Uuid::from_slice(i).ok()) else { continue };
        let known = Store::open(path).and_then(|s| load(&s)).is_ok_and(|all| all.iter().any(|p| p.id == id.to_string() && p.hosts.is_empty() && alive(p)));
        if known {
            let _ = udp.send_to(&[&b"KW1!"[..], id.as_bytes()].concat(), from);
        }
    }
}

/// The sync service. It opens the port when the first device is invited, and it waits while another KW process has the port.
pub fn serve(path: &Path, on_change: &(dyn Fn() + Sync)) -> Result<()> {
    let store = Store::open(path)?;
    loop {
        if expects_visitors(&store)? && let Ok(l) = TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)) {
            if let Ok(udp) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, PORT)) {
                let path = path.to_owned();
                std::thread::spawn(move || answer_searches(&udp, &path));
            }
            accept_loop(&l, path, on_change);
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}
