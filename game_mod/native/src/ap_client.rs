//! Background WebSocket client speaking the Archipelago JSON network protocol.
//!
//! Runs on its own thread and communicates with the 60 FPS Lua main thread via non-blocking
//! `mpsc` channels so network latency never stalls rendering or physics.

use serde_json::{json, Value};
use std::net::TcpStream;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{connect, Message, WebSocket};
use url::Url;

pub enum ClientCommand {
    Connect {
        server: String,
        slot: String,
        password: String,
    },
    Disconnect,
    SendChecks(Vec<i64>),
    SendGoal,
    SendDeathLink {
        cause: String,
    },
}

struct BridgeChannels {
    cmd_tx: Sender<ClientCommand>,
    evt_rx: Receiver<String>,
    status: String,
}

static BRIDGE: OnceLock<Mutex<BridgeChannels>> = OnceLock::new();

fn ensure_bridge() -> &'static Mutex<BridgeChannels> {
    BRIDGE.get_or_init(|| {
        let (cmd_tx, cmd_rx) = mpsc::channel::<ClientCommand>();
        let (evt_tx, evt_rx) = mpsc::channel::<String>();
        thread::spawn(move || worker_loop(cmd_rx, evt_tx));
        Mutex::new(BridgeChannels {
            cmd_tx,
            evt_rx,
            status: "disconnected".to_string(),
        })
    })
}

pub fn send_command(cmd: ClientCommand) {
    if let Ok(guard) = ensure_bridge().lock() {
        let _ = guard.cmd_tx.send(cmd);
    }
}

/// Pops one tab-delimited event line for Lua (`KIND\tFIELD1\tFIELD2...`), or `None` if queue is empty.
pub fn poll_event() -> Option<String> {
    let Ok(mut guard) = ensure_bridge().lock() else {
        return None;
    };
    let Ok(evt) = guard.evt_rx.try_recv() else {
        return None;
    };
    if let Some(st) = evt.strip_prefix("STATUS\t") {
        guard.status = st.split('\t').next().unwrap_or("unknown").to_string();
    }
    Some(evt)
}

pub fn current_status() -> String {
    ensure_bridge()
        .lock()
        .map(|g| g.status.clone())
        .unwrap_or_else(|_| "error".to_string())
}

fn set_nonblocking_socket(ws: &mut WebSocket<MaybeTlsStream<TcpStream>>) {
    match ws.get_mut() {
        MaybeTlsStream::Plain(tcp) => {
            let _ = tcp.set_nonblocking(true);
        }
        MaybeTlsStream::NativeTls(tls) => {
            let _ = tls.get_mut().set_nonblocking(true);
        }
        _ => {}
    }
}

fn try_open_ws(server: &str) -> Result<WebSocket<MaybeTlsStream<TcpStream>>, String> {
    let trimmed = server.trim();
    if trimmed.starts_with("ws://") || trimmed.starts_with("wss://") {
        let parsed = Url::parse(trimmed).map_err(|e| e.to_string())?;
        let (mut ws, _) = connect(parsed.as_str()).map_err(|e| e.to_string())?;
        set_nonblocking_socket(&mut ws);
        return Ok(ws);
    }

    // Try wss:// first (e.g. archipelago.gg), then fall back to ws:// (e.g. localhost:38281)
    for scheme in ["wss://", "ws://"] {
        let candidate = format!("{scheme}{trimmed}");
        if let Ok(parsed) = Url::parse(&candidate) {
            if let Ok((mut ws, _)) = connect(parsed.as_str()) {
                set_nonblocking_socket(&mut ws);
                return Ok(ws);
            }
        }
    }
    Err(format!("Could not connect via WSS or WS to {trimmed}"))
}

fn sanitize_field(s: &str) -> String {
    s.replace(['\t', '\r', '\n'], " ")
}

fn worker_loop(cmd_rx: Receiver<ClientCommand>, evt_tx: Sender<String>) {
    let mut active_ws: Option<WebSocket<MaybeTlsStream<TcpStream>>> = None;
    let mut pending_slot = String::new();
    let mut pending_password = String::new();

    loop {
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                ClientCommand::Connect {
                    server,
                    slot,
                    password,
                } => {
                    if let Some(mut old) = active_ws.take() {
                        let _ = old.close(None);
                    }
                    pending_slot = slot;
                    pending_password = password;
                    let _ = evt_tx.send(format!("STATUS\tconnecting\t{}", sanitize_field(&server)));
                    crate::file_log(&format!(
                        "[AP] Connecting to '{}' as slot '{}'...",
                        server, pending_slot
                    ));
                    match try_open_ws(&server) {
                        Ok(ws) => {
                            active_ws = Some(ws);
                        }
                        Err(err) => {
                            crate::file_log(&format!("[AP] Connection failed: {err}"));
                            let _ = evt_tx.send(format!("STATUS\terror\t{}", sanitize_field(&err)));
                        }
                    }
                }
                ClientCommand::Disconnect => {
                    if let Some(mut old) = active_ws.take() {
                        let _ = old.close(None);
                    }
                    let _ = evt_tx.send("STATUS\tdisconnected\tManual disconnect".to_string());
                }
                ClientCommand::SendChecks(ids) => {
                    if let Some(ws) = active_ws.as_mut() {
                        let payload = json!([{
                            "cmd": "LocationChecks",
                            "locations": ids,
                        }]);
                        let _ = ws.send(Message::Text(payload.to_string()));
                    }
                }
                ClientCommand::SendGoal => {
                    if let Some(ws) = active_ws.as_mut() {
                        // ClientStatus::CLIENT_GOAL = 30
                        let payload = json!([{
                            "cmd": "StatusUpdate",
                            "status": 30,
                        }]);
                        let _ = ws.send(Message::Text(payload.to_string()));
                    }
                }
                ClientCommand::SendDeathLink { cause } => {
                    if let Some(ws) = active_ws.as_mut() {
                        let now_sec = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .map(|d| d.as_secs_f64())
                            .unwrap_or(0.0);
                        let payload = json!([{
                            "cmd": "Bounce",
                            "tags": ["DeathLink"],
                            "data": {
                                "time": now_sec,
                                "source": pending_slot,
                                "cause": cause,
                            }
                        }]);
                        let _ = ws.send(Message::Text(payload.to_string()));
                    }
                }
            }
        }

        let mut drop_socket = false;
        if let Some(ws) = active_ws.as_mut() {
            match ws.read() {
                Ok(Message::Text(txt)) => {
                    handle_ap_packet(ws, &txt, &pending_slot, &pending_password, &evt_tx);
                }
                Ok(Message::Ping(p)) => {
                    let _ = ws.send(Message::Pong(p));
                }
                Ok(Message::Close(_)) => {
                    let _ = evt_tx.send("STATUS\tdisconnected\tServer closed connection".to_string());
                    drop_socket = true;
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(ref io_err))
                    if io_err.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(err) => {
                    crate::file_log(&format!("[AP] Socket error: {err}"));
                    let _ = evt_tx.send(format!("STATUS\tdisconnected\t{}", sanitize_field(&err.to_string())));
                    drop_socket = true;
                }
            }
        }
        if drop_socket {
            active_ws = None;
        }

        thread::sleep(Duration::from_millis(15));
    }
}

fn handle_ap_packet(
    ws: &mut WebSocket<MaybeTlsStream<TcpStream>>,
    txt: &str,
    slot: &str,
    password: &str,
    evt_tx: &Sender<String>,
) {
    let Ok(packets) = serde_json::from_str::<Vec<Value>>(txt) else {
        return;
    };
    for pkt in packets {
        let Some(cmd) = pkt.get("cmd").and_then(Value::as_str) else {
            continue;
        };
        match cmd {
            "RoomInfo" => {
                let connect_pkt = json!([{
                    "cmd": "Connect",
                    "game": "Blur",
                    "name": slot,
                    "password": password,
                    "uuid": format!("apblur-{slot}"),
                    "version": { "major": 0, "minor": 6, "build": 7, "class": "Version" },
                    "items_handling": 7,
                    "tags": ["AP", "DeathLink"],
                    "slot_data": true
                }]);
                let _ = ws.send(Message::Text(connect_pkt.to_string()));
            }
            "Connected" => {
                crate::file_log("[AP] Successfully authenticated with Archipelago server!");
                let slot_data_str = pkt
                    .get("slot_data")
                    .map(Value::to_string)
                    .unwrap_or_else(|| "{}".to_string());
                let _ = evt_tx.send(format!(
                    "STATUS\tconnected\t{}",
                    sanitize_field(&slot_data_str)
                ));
                if let Some(checked) = pkt.get("checked_locations").and_then(Value::as_array) {
                    for loc in checked {
                        if let Some(id) = loc.as_i64() {
                            let _ = evt_tx.send(format!("CHECKED\t{id}"));
                        }
                    }
                }
            }
            "ConnectionRefused" => {
                let errs = pkt
                    .get("errors")
                    .map(Value::to_string)
                    .unwrap_or_else(|| "ConnectionRefused".to_string());
                crate::file_log(&format!("[AP] ConnectionRefused: {errs}"));
                let _ = evt_tx.send(format!("STATUS\trefused\t{}", sanitize_field(&errs)));
            }
            "ReceivedItems" => {
                let start_idx = pkt.get("index").and_then(Value::as_i64).unwrap_or(0);
                if let Some(items) = pkt.get("items").and_then(Value::as_array) {
                    for (offset, item) in items.iter().enumerate() {
                        let item_id = item.get("item").and_then(Value::as_i64).unwrap_or(0);
                        let sender_slot = item.get("player").and_then(Value::as_i64).unwrap_or(0);
                        let flags = item.get("flags").and_then(Value::as_i64).unwrap_or(0);
                        let idx = start_idx + (offset as i64);
                        let _ = evt_tx.send(format!("ITEM\t{idx}\t{item_id}\t{sender_slot}\t{flags}"));
                    }
                }
            }
            "PrintJSON" => {
                if let Some(data_arr) = pkt.get("data").and_then(Value::as_array) {
                    let mut msg = String::new();
                    for part in data_arr {
                        if let Some(t) = part.get("text").and_then(Value::as_str) {
                            msg.push_str(t);
                        }
                    }
                    if !msg.trim().is_empty() {
                        let _ = evt_tx.send(format!("PRINT\t{}", sanitize_field(msg.trim())));
                    }
                }
            }
            "Bounced" => {
                let is_deathlink = pkt
                    .get("tags")
                    .and_then(Value::as_array)
                    .map(|arr| arr.iter().any(|v| v.as_str() == Some("DeathLink")))
                    .unwrap_or(false);
                if is_deathlink {
                    let source = pkt
                        .pointer("/data/source")
                        .and_then(Value::as_str)
                        .unwrap_or("Unknown");
                    if source != slot {
                        let cause = pkt
                            .pointer("/data/cause")
                            .and_then(Value::as_str)
                            .unwrap_or("DeathLink");
                        let _ = evt_tx.send(format!(
                            "DEATHLINK\t{}\t{}",
                            sanitize_field(source),
                            sanitize_field(cause)
                        ));
                    }
                }
            }
            _ => {}
        }
    }
}
