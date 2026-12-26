//! **Live Co-Authoring (LAN / Self-Hosted TCP Sync)** — real multi-user document collaboration.
//!
//! Uses a zero-dependency newline-delimited JSON protocol over TCP (`std::net`), supporting:
//! - Hosting a room on any port (localhost, office LAN/Wi-Fi, VPN, or port-forwarded cloud relay)
//! - Joining with a display name, accent color, and 6-character room code
//! - Real-time lossless WordCraft `Document` sync (`serde_json`) with revision conflict alerts
//! - Live peer presence list and session chat

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_LINE_BYTES: u64 = 4 * 1024 * 1024;
const POLL_INTERVAL: Duration = Duration::from_millis(100);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);
const HANDSHAKE_TIMEOUT_TICKS: usize = 50; // 50 * 100ms = 5s

use bharat_design::{Palette, accent_button, section_header};
use egui::{Color32, CornerRadius, RichText, ScrollArea, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use wordcraft_doc::Document;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PeerInfo {
    pub id: u64,
    pub name: String,
    pub color_hex: String,
    pub is_host: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatMessage {
    pub sender: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
enum WireMsg {
    Join { name: String, color_hex: String, room_code: String },
    Welcome { peer_id: u64, peers: Vec<PeerInfo>, revision: u64, doc_json: String },
    Presence { peers: Vec<PeerInfo> },
    DocUpdate { sender_id: u64, sender_name: String, base_rev: u64, new_rev: u64, doc_json: String },
    Chat { sender: String, text: String },
    Error { message: String },
}

pub enum CollabEvent {
    PeersChanged(Vec<PeerInfo>),
    RemoteDoc { sender_name: String, rev: u64, base_rev: Option<u64>, doc_json: String, conflict: bool },
    SyncedRev(u64),
    Chat(ChatMessage),
    Status(String),
    Disconnected(String),
}

pub struct CollabState {
    pub display_name: String,
    pub host_port: u16,
    pub host_port_draft: String,
    pub join_addr: String,
    pub room_code: String,
    pub active_role: Option<String>, // "Host" | "Editor"
    pub my_peer_id: u64,
    pub peers: Vec<PeerInfo>,
    pub chat: Vec<ChatMessage>,
    pub chat_draft: String,
    pub synced_rev: u64,
    pub last_sent_rev: u64,
    pub status: String,
    pub conflict_pending: Option<(String, u64, String)>, // (sender, rev, doc_json)
    tx_out: Option<Sender<WireMsg>>,
    rx_events: Option<Receiver<CollabEvent>>,
    server_doc: Option<Arc<Mutex<(u64, String)>>>,
    shutdown: Option<Arc<AtomicBool>>,
}

impl Drop for CollabState {
    fn drop(&mut self) {
        self.disconnect();
    }
}

impl Default for CollabState {
    fn default() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(424_242);
        let code = format!("{:06X}", seed & 0xFF_FFFF);
        Self {
            display_name: "Author".into(),
            host_port: 47_890,
            host_port_draft: "47890".into(),
            join_addr: "127.0.0.1:47890".into(),
            room_code: code,
            active_role: None,
            my_peer_id: 0,
            peers: Vec::new(),
            chat: Vec::new(),
            chat_draft: String::new(),
            synced_rev: 0,
            last_sent_rev: 0,
            status: "Offline — Host or join a LAN / self-hosted live session.".into(),
            conflict_pending: None,
            tx_out: None,
            rx_events: None,
            server_doc: None,
            shutdown: None,
        }
    }
}

impl CollabState {
    pub fn is_connected(&self) -> bool {
        self.tx_out.is_some()
    }

    pub fn host_session(&mut self, initial_doc: &Document, rev: u64) -> Result<String, String> {
        self.disconnect();
        let room_code = self.room_code.trim().to_string();
        if room_code.is_empty() {
            return Err("Room code required".into());
        }
        let bind_addr = format!("0.0.0.0:{}", self.host_port);
        let listener = TcpListener::bind(&bind_addr).map_err(|e| format!("Failed binding {bind_addr}: {e}"))?;
        let _ = listener.set_nonblocking(true);
        let local_port = listener.local_addr().map(|a| a.port()).unwrap_or(self.host_port);
        self.host_port = local_port;
        self.join_addr = format!("127.0.0.1:{local_port}");

        let doc_json = serde_json::to_string(initial_doc).map_err(|e| e.to_string())?;
        let shared_doc = Arc::new(Mutex::new((rev, doc_json)));
        let peers_map: Arc<Mutex<HashMap<u64, (PeerInfo, TcpStream)>>> = Arc::new(Mutex::new(HashMap::new()));
        let shutdown = Arc::new(AtomicBool::new(false));
        let (ev_tx, ev_rx) = mpsc::channel::<CollabEvent>();
        let (out_tx, out_rx) = mpsc::channel::<WireMsg>();

        let host_info = PeerInfo {
            id: 1,
            name: self.display_name.clone(),
            color_hex: "#2563EB".into(),
            is_host: true,
        };
        self.peers = vec![host_info.clone()];
        self.my_peer_id = 1;
        self.synced_rev = rev;
        self.last_sent_rev = rev;
        self.active_role = Some("Host".into());
        self.server_doc = Some(shared_doc.clone());
        self.shutdown = Some(shutdown.clone());

        spawn_host_relay(out_rx, peers_map.clone(), shared_doc.clone(), ev_tx.clone(), shutdown.clone());
        spawn_host_accept_loop(listener, peers_map, shared_doc, ev_tx, room_code, host_info, shutdown);

        self.tx_out = Some(out_tx);
        self.rx_events = Some(ev_rx);
        self.status = format!("Hosting on 0.0.0.0:{local_port} · Code: {}", self.room_code.trim());
        Ok(self.status.clone())
    }

    pub fn join_session(&mut self) -> Result<(), String> {
        self.disconnect();
        let addr = self.join_addr.trim().to_string();
        if addr.is_empty() {
            return Err("Join address is required".into());
        }
        let name = self.display_name.clone();
        let room_code = self.room_code.trim().to_string();
        let shutdown = Arc::new(AtomicBool::new(false));
        let (ev_tx, ev_rx) = mpsc::channel::<CollabEvent>();
        let (out_tx, out_rx) = mpsc::channel::<WireMsg>();

        let worker_shutdown = shutdown.clone();
        thread::spawn(move || {
            run_join_worker(addr, name, room_code, ev_tx, out_rx, worker_shutdown);
        });

        self.shutdown = Some(shutdown);
        self.tx_out = Some(out_tx);
        self.rx_events = Some(ev_rx);
        self.active_role = Some("Editor".into());
        self.status = format!("Connecting to {}…", self.join_addr.trim());
        Ok(())
    }

    pub fn disconnect(&mut self) {
        if let Some(flag) = self.shutdown.take() {
            flag.store(true, Ordering::Relaxed);
        }
        self.tx_out = None;
        self.rx_events = None;
        self.server_doc = None;
        self.active_role = None;
        self.peers.clear();
        self.conflict_pending = None;
        self.status = "Offline — Host or join a LAN / self-hosted live session.".into();
    }

    pub fn accept_remote(&mut self) -> Option<Document> {
        let (_sender, rev, doc_json) = self.conflict_pending.take()?;
        match serde_json::from_str::<Document>(&doc_json) {
            Ok(doc) => {
                self.synced_rev = rev;
                self.last_sent_rev = rev;
                self.status = format!("Accepted remote document (rev {rev})");
                Some(doc)
            }
            Err(e) => {
                self.status = format!("Failed to parse remote document: {e}");
                None
            }
        }
    }

    pub fn broadcast_doc(&mut self, doc: &Document, rev: u64) {
        if rev == self.last_sent_rev {
            return;
        }
        let Some(tx) = &self.tx_out else { return };
        if let Ok(doc_json) = serde_json::to_string(doc) {
            let _ = tx.send(WireMsg::DocUpdate {
                sender_id: self.my_peer_id,
                sender_name: self.display_name.clone(),
                base_rev: self.synced_rev,
                new_rev: rev,
                doc_json,
            });
            self.last_sent_rev = rev;
            self.synced_rev = rev;
        }
    }

    pub fn send_chat(&mut self, text: String) {
        let trimmed = text.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        if let Some(tx) = &self.tx_out {
            let _ = tx.send(WireMsg::Chat { sender: self.display_name.clone(), text: trimmed.clone() });
        }
        self.chat.push(ChatMessage { sender: format!("{} (you)", self.display_name), text: trimmed });
        self.chat_draft.clear();
    }

    /// Poll pending network events without blocking the UI thread.
    /// Returns `Some((sender, rev, doc))` when a remote document update should be applied.
    pub fn poll(&mut self) -> Option<(String, u64, Document)> {
        let rx = self.rx_events.as_ref()?;
        let mut incoming_doc = None;
        let mut dropped_reason: Option<String> = None;
        while let Ok(ev) = rx.try_recv() {
            match ev {
                CollabEvent::PeersChanged(peers) => self.peers = peers,
                CollabEvent::Chat(m) => self.chat.push(m),
                CollabEvent::Status(s) => self.status = s,
                CollabEvent::Disconnected(reason) => {
                    dropped_reason = Some(format!("Disconnected: {reason}"));
                }
                CollabEvent::SyncedRev(rev) => {
                    if self.conflict_pending.is_none() {
                        self.synced_rev = self.synced_rev.max(rev);
                    }
                }
                CollabEvent::RemoteDoc { sender_name, rev, base_rev, doc_json, conflict } => {
                    let local_rev = self.synced_rev.max(self.last_sent_rev);
                    let is_conflict = conflict || base_rev.is_some_and(|b| b < local_rev);
                    if is_conflict {
                        self.conflict_pending = Some((sender_name.clone(), rev, doc_json));
                        self.status = format!("Edit conflict with {sender_name} — choose how to resolve.");
                    } else if let Ok(doc) = serde_json::from_str::<Document>(&doc_json) {
                        self.synced_rev = rev;
                        self.last_sent_rev = rev;
                        self.status = format!("Synced update from {sender_name} (rev {rev})");
                        incoming_doc = Some((sender_name, rev, doc));
                    }
                }
            }
        }
        if let Some(reason) = dropped_reason {
            self.disconnect();
            self.status = reason;
        }
        incoming_doc
    }
}

fn spawn_host_relay(
    out_rx: Receiver<WireMsg>,
    peers_map: Arc<Mutex<HashMap<u64, (PeerInfo, TcpStream)>>>,
    shared_doc: Arc<Mutex<(u64, String)>>,
    ev_tx: Sender<CollabEvent>,
    shutdown: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        while !shutdown.load(Ordering::Relaxed) {
            let msg = match out_rx.recv_timeout(POLL_INTERVAL) {
                Ok(m) => m,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            };
            let outgoing = match msg {
                WireMsg::DocUpdate { sender_id, sender_name, base_rev, new_rev, doc_json } => {
                    let server_rev = if let Ok(mut d) = shared_doc.lock() {
                        let next = new_rev.max(d.0.saturating_add(1));
                        d.0 = next;
                        d.1 = doc_json.clone();
                        next
                    } else {
                        new_rev
                    };
                    let _ = ev_tx.send(CollabEvent::SyncedRev(server_rev));
                    WireMsg::DocUpdate { sender_id, sender_name, base_rev, new_rev: server_rev, doc_json }
                }
                other => other,
            };
            broadcast_to_all(&peers_map, &outgoing, None);
        }
    });
}

fn spawn_host_accept_loop(
    listener: TcpListener,
    peers_map: Arc<Mutex<HashMap<u64, (PeerInfo, TcpStream)>>>,
    shared_doc: Arc<Mutex<(u64, String)>>,
    ev_tx: Sender<CollabEvent>,
    room_code: String,
    host_info: PeerInfo,
    shutdown: Arc<AtomicBool>,
) {
    let mut next_id = 2u64;
    thread::spawn(move || {
        while !shutdown.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let id = next_id;
                    next_id += 1;
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(POLL_INTERVAL));
                    let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
                    let peers_map = peers_map.clone();
                    let shared_doc = shared_doc.clone();
                    let ev_tx = ev_tx.clone();
                    let room_code = room_code.clone();
                    let host_info = host_info.clone();
                    let shutdown = shutdown.clone();
                    thread::spawn(move || {
                        handle_peer_connection(id, stream, peers_map, shared_doc, ev_tx, room_code, host_info, shutdown);
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(POLL_INTERVAL);
                }
                Err(_) => {
                    if shutdown.load(Ordering::Relaxed) {
                        break;
                    }
                    thread::sleep(POLL_INTERVAL);
                }
            }
        }
        if let Ok(mut map) = peers_map.lock() {
            for (_, (_, s)) in map.drain() {
                let _ = s.shutdown(Shutdown::Both);
            }
        }
    });
}

fn read_join_msg(reader: &mut BufReader<TcpStream>, shutdown: &AtomicBool) -> Option<(String, String, String)> {
    let mut line = String::new();
    for _ in 0..HANDSHAKE_TIMEOUT_TICKS {
        if shutdown.load(Ordering::Relaxed) {
            return None;
        }
        match read_bounded_line(reader, &mut line) {
            Ok(0) => return None,
            Ok(_) if line.ends_with('\n') => {
                return match serde_json::from_str::<WireMsg>(&line) {
                    Ok(WireMsg::Join { name, color_hex, room_code }) => Some((name, color_hex, room_code)),
                    _ => None,
                };
            }
            Ok(_) => return None,
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted) => {}
            Err(_) => return None,
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn handle_peer_connection(
    id: u64,
    stream: TcpStream,
    peers_map: Arc<Mutex<HashMap<u64, (PeerInfo, TcpStream)>>>,
    shared_doc: Arc<Mutex<(u64, String)>>,
    ev_tx: Sender<CollabEvent>,
    room_code: String,
    host_info: PeerInfo,
    shutdown: Arc<AtomicBool>,
) {
    let Ok(mut write_stream) = stream.try_clone() else { return };
    let mut reader = BufReader::new(stream);
    let Some((name, color_hex, join_code)) = read_join_msg(&mut reader, &shutdown) else {
        return;
    };
    let trimmed_join = join_code.trim();
    if trimmed_join.is_empty() {
        let _ = send_wire(&mut write_stream, &WireMsg::Error { message: "Room code required".into() });
        return;
    }
    if !trimmed_join.eq_ignore_ascii_case(&room_code) {
        let _ = send_wire(&mut write_stream, &WireMsg::Error { message: "Invalid room code".into() });
        return;
    }

    let peer = PeerInfo { id, name: name.clone(), color_hex, is_host: false };
    let (rev, doc_json) = shared_doc.lock().map(|d| d.clone()).unwrap_or_default();
    let all_peers = {
        let Ok(mut map) = peers_map.lock() else { return };
        map.insert(id, (peer, write_stream));
        let mut list = vec![host_info.clone()];
        list.extend(map.values().map(|(p, _)| p.clone()));
        list
    };
    if let Ok(mut map) = peers_map.lock()
        && let Some((_, ws)) = map.get_mut(&id)
    {
        let _ = send_wire(ws, &WireMsg::Welcome { peer_id: id, peers: all_peers.clone(), revision: rev, doc_json });
    }
    broadcast_to_all(&peers_map, &WireMsg::Presence { peers: all_peers.clone() }, Some(id));
    let _ = ev_tx.send(CollabEvent::PeersChanged(all_peers));
    let _ = ev_tx.send(CollabEvent::Status(format!("{name} joined the live session")));

    let mut line = String::new();
    while !shutdown.load(Ordering::Relaxed) {
        match read_bounded_line(&mut reader, &mut line) {
            Ok(0) => break,
            Ok(_) if !line.ends_with('\n') => break,
            Ok(_) => {
                let parsed = serde_json::from_str::<WireMsg>(&line);
                line.clear();
                let Ok(msg) = parsed else { continue };
                handle_peer_wire_msg(id, msg, &peers_map, &shared_doc, &ev_tx);
            }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted) => {}
            Err(_) => break,
        }
    }

    let remaining = {
        let Ok(mut map) = peers_map.lock() else { return };
        if let Some((_, ws)) = map.remove(&id) {
            let _ = ws.shutdown(Shutdown::Both);
        }
        let mut list = vec![host_info];
        list.extend(map.values().map(|(p, _)| p.clone()));
        list
    };
    if !shutdown.load(Ordering::Relaxed) {
        broadcast_to_all(&peers_map, &WireMsg::Presence { peers: remaining.clone() }, None);
        let _ = ev_tx.send(CollabEvent::PeersChanged(remaining));
        let _ = ev_tx.send(CollabEvent::Status(format!("{name} left the session")));
    }
}

fn handle_peer_wire_msg(
    id: u64,
    msg: WireMsg,
    peers_map: &Arc<Mutex<HashMap<u64, (PeerInfo, TcpStream)>>>,
    shared_doc: &Arc<Mutex<(u64, String)>>,
    ev_tx: &Sender<CollabEvent>,
) {
    match msg {
        WireMsg::DocUpdate { sender_id, sender_name, base_rev, new_rev, doc_json } => {
            let (server_rev, conflict) = if let Ok(mut d) = shared_doc.lock() {
                let c = base_rev < d.0;
                let next = new_rev.max(d.0.saturating_add(1));
                d.0 = next;
                d.1 = doc_json.clone();
                (next, c)
            } else {
                (new_rev, false)
            };
            let relay = WireMsg::DocUpdate {
                sender_id,
                sender_name: sender_name.clone(),
                base_rev,
                new_rev: server_rev,
                doc_json: doc_json.clone(),
            };
            broadcast_to_all(peers_map, &relay, Some(id));
            let _ = ev_tx.send(CollabEvent::RemoteDoc {
                sender_name,
                rev: server_rev,
                base_rev: Some(base_rev),
                doc_json,
                conflict,
            });
        }
        WireMsg::Chat { sender, text } => {
            let relay = WireMsg::Chat { sender: sender.clone(), text: text.clone() };
            broadcast_to_all(peers_map, &relay, Some(id));
            let _ = ev_tx.send(CollabEvent::Chat(ChatMessage { sender, text }));
        }
        _ => {}
    }
}

fn connect_with_shutdown(addr: &str, shutdown: &AtomicBool) -> Result<TcpStream, String> {
    let addrs: Vec<_> = addr.to_socket_addrs().map_err(|e| format!("Cannot resolve {addr}: {e}"))?.collect();
    if addrs.is_empty() {
        return Err(format!("Cannot resolve {addr}: no addresses found"));
    }
    let mut last_err = None;
    for sock_addr in addrs {
        if shutdown.load(Ordering::Relaxed) {
            return Err("Connection cancelled".into());
        }
        match TcpStream::connect_timeout(&sock_addr, CONNECT_TIMEOUT) {
            Ok(s) => return Ok(s),
            Err(e) => last_err = Some(e),
        }
    }
    let err = last_err.map(|e| e.to_string()).unwrap_or_else(|| "unknown error".into());
    Err(format!("Cannot connect to {addr}: {err}"))
}

fn run_join_worker(
    addr: String,
    name: String,
    room_code: String,
    ev_tx: Sender<CollabEvent>,
    out_rx: Receiver<WireMsg>,
    shutdown: Arc<AtomicBool>,
) {
    let mut stream = match connect_with_shutdown(&addr, &shutdown) {
        Ok(s) => s,
        Err(msg) => {
            if !shutdown.load(Ordering::Relaxed) {
                let _ = ev_tx.send(CollabEvent::Disconnected(msg));
            }
            return;
        }
    };
    if shutdown.load(Ordering::Relaxed) {
        let _ = stream.shutdown(Shutdown::Both);
        return;
    }
    let _ = stream.set_read_timeout(Some(POLL_INTERVAL));
    let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));

    if let Err(e) = send_wire(&mut stream, &WireMsg::Join { name, color_hex: "#16A34A".into(), room_code }) {
        let _ = ev_tx.send(CollabEvent::Disconnected(format!("Handshake failed: {e}")));
        return;
    }
    let _ = ev_tx.send(CollabEvent::Status(format!("Connected to {addr}")));

    let Ok(read_stream) = stream.try_clone() else {
        let _ = ev_tx.send(CollabEvent::Disconnected("Failed to clone socket".into()));
        return;
    };

    // Outbound writer thread.
    let writer_shutdown = shutdown.clone();
    thread::spawn(move || {
        let mut ws = stream;
        while !writer_shutdown.load(Ordering::Relaxed) {
            match out_rx.recv_timeout(POLL_INTERVAL) {
                Ok(msg) => {
                    if send_wire(&mut ws, &msg).is_err() {
                        break;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        let _ = ws.shutdown(Shutdown::Both);
    });

    // Inbound reader loop.
    let mut reader = BufReader::new(read_stream);
    let mut line = String::new();
    while !shutdown.load(Ordering::Relaxed) {
        match read_bounded_line(&mut reader, &mut line) {
            Ok(0) => {
                let _ = ev_tx.send(CollabEvent::Disconnected("Host closed connection".into()));
                break;
            }
            Ok(_) if !line.ends_with('\n') => {
                let _ = ev_tx.send(CollabEvent::Disconnected("Host closed connection".into()));
                break;
            }
            Ok(_) => {
                let parsed = serde_json::from_str::<WireMsg>(&line);
                line.clear();
                let Ok(msg) = parsed else { continue };
                if !dispatch_client_wire_msg(msg, &ev_tx) {
                    break;
                }
            }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted) => {}
            Err(e) => {
                if !shutdown.load(Ordering::Relaxed) {
                    let _ = ev_tx.send(CollabEvent::Disconnected(format!("Connection error: {e}")));
                }
                break;
            }
        }
    }
    shutdown.store(true, Ordering::Relaxed);
}

fn dispatch_client_wire_msg(msg: WireMsg, ev_tx: &Sender<CollabEvent>) -> bool {
    match msg {
        WireMsg::Welcome { peer_id, peers, revision, doc_json } => {
            let _ = ev_tx.send(CollabEvent::Status(format!("Joined room as peer #{peer_id}")));
            let _ = ev_tx.send(CollabEvent::PeersChanged(peers));
            let _ = ev_tx.send(CollabEvent::RemoteDoc {
                sender_name: "Host".into(),
                rev: revision,
                base_rev: None,
                doc_json,
                conflict: false,
            });
        }
        WireMsg::Presence { peers } => {
            let _ = ev_tx.send(CollabEvent::PeersChanged(peers));
        }
        WireMsg::DocUpdate { sender_name, base_rev, new_rev, doc_json, .. } => {
            let _ = ev_tx.send(CollabEvent::RemoteDoc {
                sender_name,
                rev: new_rev,
                base_rev: Some(base_rev),
                doc_json,
                conflict: false,
            });
        }
        WireMsg::Chat { sender, text } => {
            let _ = ev_tx.send(CollabEvent::Chat(ChatMessage { sender, text }));
        }
        WireMsg::Error { message } => {
            let _ = ev_tx.send(CollabEvent::Disconnected(message));
            return false;
        }
        WireMsg::Join { .. } => {}
    }
    true
}

/// Read a single newline-delimited frame bounded to `MAX_LINE_BYTES` bytes.
/// Preserves partial bytes in `buf` across `WouldBlock`/`TimedOut`/`Interrupted`
/// so callers can poll `shutdown` without corrupting fragmented TCP frames.
fn read_bounded_line<R: BufRead>(reader: &mut R, buf: &mut String) -> std::io::Result<usize> {
    let remaining = MAX_LINE_BYTES.saturating_sub(buf.len() as u64);
    if remaining == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("incoming line exceeds {MAX_LINE_BYTES} byte limit"),
        ));
    }
    let limit = remaining.saturating_add(1);
    let n = reader.by_ref().take(limit).read_line(buf)?;
    if n == 0 {
        return Ok(0);
    }
    if (buf.len() as u64) > MAX_LINE_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("incoming line exceeds {MAX_LINE_BYTES} byte limit"),
        ));
    }
    Ok(n)
}

fn send_wire(stream: &mut TcpStream, msg: &WireMsg) -> std::io::Result<()> {
    let mut bytes = serde_json::to_vec(msg).map_err(std::io::Error::other)?;
    bytes.push(b'\n');
    stream.write_all(&bytes)?;
    stream.flush()
}

fn broadcast_to_all(peers: &Arc<Mutex<HashMap<u64, (PeerInfo, TcpStream)>>>, msg: &WireMsg, skip_id: Option<u64>) {
    let Ok(mut map) = peers.lock() else { return };
    for (id, (_, stream)) in map.iter_mut() {
        if skip_id == Some(*id) {
            continue;
        }
        let _ = send_wire(stream, msg);
    }
}

/// Draw the Live Co-Authoring modal window.
pub fn show_collab_modal(
    ctx: &egui::Context,
    pal: &Palette,
    state: &mut CollabState,
    current_doc: &Document,
    current_rev: u64,
) -> (bool, Option<Document>) {
    let mut keep_open = true;
    let mut apply_doc = None;

    if state.is_connected() {
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    egui::Window::new("Live Co-Authoring (LAN / Self-Hosted Sync)")
        .collapsible(false)
        .resizable(true)
        .default_width(520.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            egui::Frame::NONE
                .fill(pal.card)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::same(16))
                .shadow(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: pal.shadow }),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                section_header(ui, "Live Document Collaboration", "LAN / Self-Hosted real-time TCP sync", pal);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        keep_open = false;
                    }
                });
            });
            ui.label(
                RichText::new("Real-time multi-user TCP sync for office LAN/Wi-Fi, VPN, or any self-hosted relay.")
                    .size(11.0)
                    .color(pal.ink_muted),
            );
            ui.add_space(6.0);

            egui::Grid::new("bo-collab-cfg").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label("Your Name:");
                ui.text_edit_singleline(&mut state.display_name);
                ui.end_row();
                ui.label("Room Code:");
                ui.text_edit_singleline(&mut state.room_code);
                ui.end_row();
                ui.label("Host Port:");
                if ui.text_edit_singleline(&mut state.host_port_draft).changed()
                    && let Ok(p) = state.host_port_draft.trim().parse::<u16>()
                {
                    state.host_port = p;
                }
                ui.end_row();
                ui.label("Join Address:");
                ui.text_edit_singleline(&mut state.join_addr);
                ui.end_row();
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if !state.is_connected() {
                    if accent_button(ui, "Host Live Room", pal)
                        && let Err(e) = state.host_session(current_doc, current_rev)
                    {
                        state.status = e;
                    }
                    if ui.button("Join Room").clicked()
                        && let Err(e) = state.join_session()
                    {
                        state.status = e;
                    }
                } else {
                    if accent_button(ui, "Push Now", pal) {
                        state.last_sent_rev = current_rev.wrapping_sub(1);
                        state.broadcast_doc(current_doc, current_rev);
                    }
                    if ui.button("Leave Session").clicked() {
                        state.disconnect();
                    }
                }
            });

            ui.add_space(4.0);
            ui.label(RichText::new(&state.status).size(11.0).color(if state.is_connected() { Color32::from_rgb(0x16, 0xA3, 0x4A) } else { pal.ink_muted }));

            if let Some((sender, rev, _)) = state.conflict_pending.clone() {
                ui.add_space(6.0);
                egui::Frame::NONE
                    .fill(pal.accent_soft)
                    .stroke(Stroke::new(1.0, pal.saffron))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.label(RichText::new(format!("Concurrent edit conflict from {sender} (rev {rev})")).strong().size(11.2).color(pal.ink));
                        ui.horizontal(|ui| {
                            if ui.small_button("Accept Remote").clicked() {
                                apply_doc = state.accept_remote();
                            }
                            if ui.small_button("Keep Mine & Push").clicked() {
                                if let Some((_, rev, _)) = state.conflict_pending.take() {
                                    state.synced_rev = rev;
                                }
                                let push_rev = current_rev.max(state.synced_rev.saturating_add(1));
                                state.last_sent_rev = push_rev.wrapping_sub(1);
                                state.broadcast_doc(current_doc, push_rev);
                            }
                        });
                    });
            }

            if !state.peers.is_empty() {
                ui.separator();
                ui.label(RichText::new(format!("Active Collaborators ({})", state.peers.len())).size(11.2).strong().color(pal.ink));
                ui.horizontal_wrapped(|ui| {
                    for p in &state.peers {
                        let role = if p.is_host { "Host" } else { "Editor" };
                        egui::Frame::NONE
                            .fill(pal.card_alt)
                            .stroke(Stroke::new(1.0, pal.divider))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(egui::Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.label(RichText::new(format!("● {} ({role})", p.name)).size(11.0).color(pal.ink));
                            });
                    }
                });
            }

            if state.is_connected() {
                ui.separator();
                ui.label(RichText::new("Session Chat").size(11.2).strong().color(pal.ink));
                ScrollArea::vertical().max_height(130.0).show(ui, |ui| {
                    for m in &state.chat {
                        ui.label(RichText::new(format!("{}: {}", m.sender, m.text)).size(11.0).color(pal.ink));
                    }
                });
                ui.horizontal(|ui| {
                    let resp = ui.text_edit_singleline(&mut state.chat_draft);
                    let enter_sent = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if enter_sent || ui.small_button("Send").clicked() {
                        let msg = state.chat_draft.clone();
                        state.send_chat(msg);
                        if enter_sent {
                            resp.request_focus();
                        }
                    }
                });
            }
        });

    (keep_open, apply_doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bharat_templates::create_document;

    #[test]
    fn tcp_host_and_client_sync_document_and_chat() {
        let mut host = CollabState::default();
        host.display_name = "Alice".into();
        host.host_port = 0; // ephemeral OS port
        let doc = create_document("blank");
        host.host_session(&doc, 1).expect("host bind");

        let mut client = CollabState::default();
        client.display_name = "Bob".into();
        client.join_addr = host.join_addr.clone();
        client.room_code = host.room_code.clone();
        client.join_session().expect("client join");

        // Allow handshake & presence sync.
        let mut got_welcome = false;
        for _ in 0..30 {
            thread::sleep(Duration::from_millis(20));
            if client.poll().is_some() {
                got_welcome = true;
            }
            let _ = host.poll();
            if got_welcome && host.peers.len() == 2 {
                break;
            }
        }
        assert!(got_welcome, "client should receive initial document snapshot");
        assert_eq!(host.peers.len(), 2, "host should see Alice and Bob");

        client.send_chat("Namaste team!".into());
        let mut got_chat = false;
        for _ in 0..20 {
            thread::sleep(Duration::from_millis(20));
            let _ = host.poll();
            if host.chat.iter().any(|m| m.text == "Namaste team!") {
                got_chat = true;
                break;
            }
        }
        assert!(got_chat, "host should receive chat message");
        client.disconnect();
        host.disconnect();
    }

    #[test]
    fn rejects_empty_and_wrong_room_code() {
        let mut host = CollabState::default();
        host.display_name = "Alice".into();
        host.host_port = 0;
        let doc = create_document("blank");
        host.host_session(&doc, 1).expect("host bind");

        // Host itself rejects blank room code.
        let mut blank_host = CollabState::default();
        blank_host.host_port = 0;
        blank_host.room_code = "   ".into();
        assert_eq!(blank_host.host_session(&doc, 1).unwrap_err(), "Room code required");

        // Client with empty room code is rejected.
        let mut empty_client = CollabState::default();
        empty_client.join_addr = host.join_addr.clone();
        empty_client.room_code = String::new();
        empty_client.join_session().expect("spawn join");
        for _ in 0..50 {
            thread::sleep(Duration::from_millis(20));
            let _ = empty_client.poll();
            if !empty_client.is_connected() {
                break;
            }
        }
        assert!(!empty_client.is_connected(), "empty room code must disconnect");
        assert!(empty_client.status.contains("Room code required"), "status was: {}", empty_client.status);

        // Client with wrong room code is rejected.
        let mut wrong_client = CollabState::default();
        wrong_client.join_addr = host.join_addr.clone();
        wrong_client.room_code = "BADCOD".into();
        wrong_client.join_session().expect("spawn join");
        for _ in 0..50 {
            thread::sleep(Duration::from_millis(20));
            let _ = wrong_client.poll();
            if !wrong_client.is_connected() {
                break;
            }
        }
        assert!(!wrong_client.is_connected(), "wrong room code must disconnect");
        assert!(wrong_client.status.contains("Invalid room code"), "status was: {}", wrong_client.status);

        host.disconnect();
    }

    #[test]
    fn detects_conflict_and_accept_remote_updates_synced_rev() {
        let mut host = CollabState::default();
        host.display_name = "Alice".into();
        host.host_port = 0;
        let doc_v1 = create_document("blank");
        let doc_a = create_document("blank");
        let doc_b = create_document("blank");
        host.host_session(&doc_v1, 1).expect("host bind");

        let mut client = CollabState::default();
        client.display_name = "Bob".into();
        client.join_addr = host.join_addr.clone();
        client.room_code = host.room_code.clone();
        client.join_session().expect("client join");

        let mut joined = false;
        for _ in 0..50 {
            thread::sleep(Duration::from_millis(20));
            if client.poll().is_some() {
                joined = true;
            }
            let _ = host.poll();
            if joined && host.peers.len() == 2 {
                break;
            }
        }
        assert!(joined, "client should receive welcome snapshot");
        assert_eq!(client.synced_rev, 1);

        // Host edits first (base_rev=1 -> new_rev=2). Wait until relay updates shared_doc,
        // without polling client yet so client still has base_rev=1.
        host.broadcast_doc(&doc_a, 2);
        for _ in 0..30 {
            thread::sleep(Duration::from_millis(10));
            let rev = host.server_doc.as_ref().and_then(|d| d.lock().ok().map(|g| g.0)).unwrap_or(0);
            if rev >= 2 {
                break;
            }
        }

        // Client concurrently edits from base_rev=1 -> new_rev=2.
        client.broadcast_doc(&doc_b, 2);
        assert_eq!(client.synced_rev, 2);

        // Both sides should now observe a conflict with atomic server_rev.
        for _ in 0..50 {
            thread::sleep(Duration::from_millis(20));
            let _ = client.poll();
            let _ = host.poll();
            if client.conflict_pending.is_some() && host.conflict_pending.is_some() {
                break;
            }
        }
        assert!(client.conflict_pending.is_some(), "client must detect base_rev < local_rev conflict");
        assert!(host.conflict_pending.is_some(), "host must detect base_rev < server_rev conflict");

        let host_remote_rev = host.conflict_pending.as_ref().map(|(_, r, _)| *r).unwrap();
        assert_eq!(host_remote_rev, 3, "host should assign atomic server_rev = 3");
        assert!(host.accept_remote().is_some());
        assert_eq!(host.synced_rev, 3);
        assert!(host.conflict_pending.is_none());

        let client_remote_rev = client.conflict_pending.as_ref().map(|(_, r, _)| *r).unwrap();
        assert!(client.accept_remote().is_some());
        assert_eq!(client.synced_rev, client_remote_rev);
        assert!(client.conflict_pending.is_none());

        client.disconnect();
        host.disconnect();
    }

    #[test]
    fn read_bounded_line_rejects_oversized_line() {
        let mut oversized = vec![b'a'; (MAX_LINE_BYTES as usize) + 64];
        oversized.push(b'\n');
        let mut reader = BufReader::new(oversized.as_slice());
        let mut buf = String::new();
        let err = read_bounded_line(&mut reader, &mut buf).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    }
}
