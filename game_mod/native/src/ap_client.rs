//! Background WebSocket client speaking the Archipelago JSON network protocol,
//! with full RFC 6455 + RFC 7692 (`permessage-deflate`) compression support for `archipelago.gg`.
//!
//! Runs on its own thread and communicates with the 60 FPS Lua main thread via non-blocking
//! `mpsc` channels so network latency never stalls rendering or physics.

use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};
use native_tls::{TlsConnector, TlsStream};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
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

// ---------------------------------------------------------------------------
// Minimal RFC 6455 + RFC 7692 (`permessage-deflate`) WebSocket Client
// ---------------------------------------------------------------------------

enum Transport {
    Plain(TcpStream),
    Tls(TlsStream<TcpStream>),
}

impl Transport {
    fn set_nonblocking(&mut self, nb: bool) {
        match self {
            Self::Plain(tcp) => {
                let _ = tcp.set_nonblocking(nb);
            }
            Self::Tls(tls) => {
                let _ = tls.get_mut().set_nonblocking(nb);
            }
        }
    }

    fn read_bytes(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Plain(tcp) => tcp.read(buf),
            Self::Tls(tls) => tls.read(buf),
        }
    }

    fn write_all_retry(&mut self, mut data: &[u8]) -> Result<(), String> {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !data.is_empty() {
            let res = match self {
                Self::Plain(tcp) => tcp.write(data),
                Self::Tls(tls) => tls.write(data),
            };
            match res {
                Ok(0) => return Err("Socket closed during write".to_string()),
                Ok(n) => data = &data[n..],
                Err(ref e)
                    if (e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::Interrupted)
                        && Instant::now() < deadline =>
                {
                    thread::sleep(Duration::from_millis(2));
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        let flush_res = match self {
            Self::Plain(tcp) => tcp.flush(),
            Self::Tls(tls) => tls.flush(),
        };
        if let Err(e) = flush_res {
            if e.kind() != ErrorKind::WouldBlock {
                return Err(e.to_string());
            }
        }
        Ok(())
    }
}

struct RawFrame {
    fin: bool,
    rsv1: bool,
    opcode: u8,
    payload: Vec<u8>,
}

enum WsIncoming {
    Text(String),
    Closed,
}

struct WsClient {
    transport: Transport,
    rx_buf: Vec<u8>,
    frag_buf: Vec<u8>,
    frag_opcode: Option<u8>,
    frag_compressed: bool,
    deflate_enabled: bool,
    server_no_context_takeover: bool,
    client_no_context_takeover: bool,
    decompressor: Decompress,
    compressor: Compress,
    prng_state: u64,
}

fn base64_encode_16(bytes: &[u8; 16]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(24);
    let mut i = 0usize;
    while i < 16 {
        let b0 = bytes[i] as u32;
        let b1 = if i + 1 < 16 { bytes[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < 16 { bytes[i + 2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if i + 1 < 16 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < 16 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

impl WsClient {
    fn connect_url(parsed: &Url) -> Result<Self, String> {
        let is_tls = match parsed.scheme() {
            "wss" => true,
            "ws" => false,
            other => return Err(format!("Unsupported scheme: {other}")),
        };
        let host = parsed
            .host_str()
            .ok_or_else(|| "Missing host in URL".to_string())?;
        let default_port = if is_tls { 443 } else { 80 };
        let port = parsed.port().unwrap_or(default_port);

        let addrs: Vec<_> = (host, port)
            .to_socket_addrs()
            .map_err(|e| format!("DNS error for {host}:{port}: {e}"))?
            .collect();
        if addrs.is_empty() {
            return Err(format!("Could not resolve {host}:{port}"));
        }

        let mut tcp_opt = None;
        let mut last_err = String::new();
        for addr in addrs {
            match TcpStream::connect_timeout(&addr, Duration::from_secs(6)) {
                Ok(s) => {
                    tcp_opt = Some(s);
                    break;
                }
                Err(e) => last_err = e.to_string(),
            }
        }
        let tcp = tcp_opt.ok_or_else(|| format!("TCP connect failed: {last_err}"))?;
        let _ = tcp.set_nodelay(true);
        let _ = tcp.set_read_timeout(Some(Duration::from_secs(6)));
        let _ = tcp.set_write_timeout(Some(Duration::from_secs(6)));

        let mut transport = if is_tls {
            let connector = TlsConnector::new().map_err(|e| format!("TLS init error: {e}"))?;
            let tls = connector
                .connect(host, tcp)
                .map_err(|e| format!("TLS handshake failed: {e}"))?;
            Transport::Tls(tls)
        } else {
            Transport::Plain(tcp)
        };

        let mut seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        if seed == 0 {
            seed = 0xA5A5_5A5A_F0F0_0F0F;
        }
        let mut key_bytes = [0u8; 16];
        for chunk in key_bytes.chunks_exact_mut(8) {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            chunk.copy_from_slice(&seed.to_le_bytes());
        }
        let sec_key = base64_encode_16(&key_bytes);

        let mut path_q = parsed.path().to_string();
        if path_q.is_empty() {
            path_q.push('/');
        }
        if let Some(q) = parsed.query() {
            path_q.push('?');
            path_q.push_str(q);
        }
        let host_hdr = if parsed.port().is_some() {
            format!("{host}:{port}")
        } else {
            host.to_string()
        };

        // Offer RFC 7692 `permessage-deflate` so `archipelago.gg` negotiates compressed WebSockets!
        let req = format!(
            "GET {path_q} HTTP/1.1\r\n\
             Host: {host_hdr}\r\n\
             Upgrade: websocket\r\n\
             Connection: Upgrade\r\n\
             Sec-WebSocket-Key: {sec_key}\r\n\
             Sec-WebSocket-Version: 13\r\n\
             Sec-WebSocket-Extensions: permessage-deflate\r\n\
             User-Agent: apBlur/0.2.2\r\n\r\n"
        );
        transport.write_all_retry(req.as_bytes())?;

        let mut rx_buf = Vec::with_capacity(16384);
        let mut tmp = [0u8; 4096];
        let hdr_end = loop {
            if let Some(pos) = rx_buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos;
            }
            if rx_buf.len() > 32768 {
                return Err("WebSocket HTTP handshake header too large".to_string());
            }
            let n = transport
                .read_bytes(&mut tmp)
                .map_err(|e| format!("Handshake read error: {e}"))?;
            if n == 0 {
                return Err("Server closed socket during WebSocket handshake".to_string());
            }
            rx_buf.extend_from_slice(&tmp[..n]);
        };

        let hdr_str = String::from_utf8_lossy(&rx_buf[..hdr_end]).to_string();
        // Retain any WebSocket frames (such as `RoomInfo`) that arrived right after `\r\n\r\n`!
        rx_buf.drain(..hdr_end + 4);

        let mut lines = hdr_str.lines();
        let status_line = lines.next().unwrap_or("");
        if !status_line.contains(" 101 ") && !status_line.ends_with(" 101") {
            return Err(format!("HTTP Upgrade rejected: {status_line}"));
        }

        let mut deflate_enabled = false;
        let mut server_no_ctx = false;
        let mut client_no_ctx = false;

        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                if k.trim().eq_ignore_ascii_case("sec-websocket-extensions") {
                    for ext in v.split(',') {
                        let mut parts = ext.split(';').map(str::trim);
                        if let Some(name) = parts.next() {
                            if name.eq_ignore_ascii_case("permessage-deflate") {
                                deflate_enabled = true;
                                for param in parts {
                                    let p_name = param
                                        .split_once('=')
                                        .map(|(pk, _)| pk.trim())
                                        .unwrap_or(param);
                                    if p_name.eq_ignore_ascii_case("server_no_context_takeover") {
                                        server_no_ctx = true;
                                    } else if p_name.eq_ignore_ascii_case("client_no_context_takeover")
                                    {
                                        client_no_ctx = true;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        transport.set_nonblocking(true);
        crate::file_log(&format!(
            "[AP] WebSocket handshake OK (tls={is_tls}, permessage_deflate={deflate_enabled}, server_no_ctx={server_no_ctx}, client_no_ctx={client_no_ctx})"
        ));

        Ok(Self {
            transport,
            rx_buf,
            frag_buf: Vec::new(),
            frag_opcode: None,
            frag_compressed: false,
            deflate_enabled,
            server_no_context_takeover: server_no_ctx,
            client_no_context_takeover: client_no_ctx,
            decompressor: Decompress::new(false),
            compressor: Compress::new(Compression::fast(), false),
            prng_state: seed,
        })
    }

    fn next_mask(&mut self) -> [u8; 4] {
        let mut x = self.prng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.prng_state = x;
        (x as u32).to_le_bytes()
    }

    fn send_raw_frame(&mut self, opcode: u8, rsv1: bool, payload: &[u8]) -> Result<(), String> {
        let mut frame = Vec::with_capacity(14 + payload.len());
        let b0 = 0x80u8 | (if rsv1 { 0x40 } else { 0 }) | (opcode & 0x0F);
        frame.push(b0);

        let len = payload.len();
        if len <= 125 {
            frame.push(0x80 | (len as u8));
        } else if len <= 65535 {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(len as u64).to_be_bytes());
        }

        let mask = self.next_mask();
        frame.extend_from_slice(&mask);
        for (i, &b) in payload.iter().enumerate() {
            frame.push(b ^ mask[i & 3]);
        }
        self.transport.write_all_retry(&frame)
    }

    fn send_text(&mut self, text: &str) -> Result<(), String> {
        let raw = text.as_bytes();
        if self.deflate_enabled && raw.len() >= 96 {
            let mut comp = Vec::with_capacity(raw.len() + 128);
            let mut in_pos = 0usize;
            while in_pos < raw.len() {
                let spare = comp.capacity() - comp.len();
                if spare < 256 {
                    comp.reserve(1024);
                }
                let before_in = self.compressor.total_in();
                let before_out = self.compressor.total_out();
                self.compressor
                    .compress_vec(&raw[in_pos..], &mut comp, FlushCompress::Sync)
                    .map_err(|e| format!("DEFLATE compress error: {e}"))?;
                let consumed = (self.compressor.total_in() - before_in) as usize;
                let produced = (self.compressor.total_out() - before_out) as usize;
                in_pos += consumed;
                if consumed == 0 && produced == 0 {
                    if spare >= 1024 {
                        break;
                    }
                    comp.reserve(2048);
                }
            }
            while !comp.ends_with(&[0x00, 0x00, 0xFF, 0xFF]) {
                comp.reserve(512);
                let before_out = self.compressor.total_out();
                self.compressor
                    .compress_vec(&[], &mut comp, FlushCompress::Sync)
                    .map_err(|e| format!("DEFLATE compress flush error: {e}"))?;
                if self.compressor.total_out() == before_out {
                    break;
                }
            }
            if comp.ends_with(&[0x00, 0x00, 0xFF, 0xFF]) {
                comp.truncate(comp.len() - 4);
            }
            if self.client_no_context_takeover {
                self.compressor.reset();
            }
            self.send_raw_frame(0x1, true, &comp)
        } else {
            self.send_raw_frame(0x1, false, raw)
        }
    }

    fn close(&mut self) {
        let _ = self.send_raw_frame(0x8, false, &[]);
    }

    fn pump_socket(&mut self) -> Result<bool, String> {
        let mut tmp = [0u8; 8192];
        loop {
            match self.transport.read_bytes(&mut tmp) {
                Ok(0) => return Ok(true),
                Ok(n) => self.rx_buf.extend_from_slice(&tmp[..n]),
                Err(ref e)
                    if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::TimedOut =>
                {
                    return Ok(false);
                }
                Err(ref e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => return Err(e.to_string()),
            }
        }
    }

    fn try_pop_frame(&mut self) -> Option<RawFrame> {
        if self.rx_buf.len() < 2 {
            return None;
        }
        let b0 = self.rx_buf[0];
        let b1 = self.rx_buf[1];
        let fin = (b0 & 0x80) != 0;
        let rsv1 = (b0 & 0x40) != 0;
        let opcode = b0 & 0x0F;
        let masked = (b1 & 0x80) != 0;
        let len7 = (b1 & 0x7F) as usize;

        let (mut hdr_len, payload_len) = if len7 <= 125 {
            (2usize, len7)
        } else if len7 == 126 {
            if self.rx_buf.len() < 4 {
                return None;
            }
            let n = u16::from_be_bytes([self.rx_buf[2], self.rx_buf[3]]) as usize;
            (4usize, n)
        } else {
            if self.rx_buf.len() < 10 {
                return None;
            }
            let mut arr = [0u8; 8];
            arr.copy_from_slice(&self.rx_buf[2..10]);
            (10usize, u64::from_be_bytes(arr) as usize)
        };

        let mask_key = if masked {
            if self.rx_buf.len() < hdr_len + 4 {
                return None;
            }
            let k = [
                self.rx_buf[hdr_len],
                self.rx_buf[hdr_len + 1],
                self.rx_buf[hdr_len + 2],
                self.rx_buf[hdr_len + 3],
            ];
            hdr_len += 4;
            Some(k)
        } else {
            None
        };

        let total_len = hdr_len.saturating_add(payload_len);
        if self.rx_buf.len() < total_len {
            return None;
        }

        let mut payload = self.rx_buf[hdr_len..total_len].to_vec();
        self.rx_buf.drain(..total_len);

        if let Some(k) = mask_key {
            for (i, b) in payload.iter_mut().enumerate() {
                *b ^= k[i & 3];
            }
        }

        Some(RawFrame {
            fin,
            rsv1,
            opcode,
            payload,
        })
    }

    fn decompress_message(&mut self, mut compressed: Vec<u8>) -> Result<Vec<u8>, String> {
        compressed.extend_from_slice(&[0x00, 0x00, 0xFF, 0xFF]);
        let mut out = Vec::with_capacity(compressed.len().saturating_mul(3) + 256);
        let mut in_pos = 0usize;

        while in_pos < compressed.len() {
            let spare = out.capacity() - out.len();
            if spare < 4096 {
                out.reserve(16384);
            }
            let before_in = self.decompressor.total_in();
            let before_out = self.decompressor.total_out();
            let status = self
                .decompressor
                .decompress_vec(&compressed[in_pos..], &mut out, FlushDecompress::Sync)
                .map_err(|e| format!("DEFLATE decompress error: {e}"))?;
            let consumed = (self.decompressor.total_in() - before_in) as usize;
            let produced = (self.decompressor.total_out() - before_out) as usize;
            in_pos += consumed;

            if status == Status::StreamEnd {
                self.decompressor.reset(false);
                return Ok(out);
            }
            if consumed == 0 && produced == 0 {
                if spare >= 16384 {
                    break;
                }
                out.reserve(32768);
            }
        }

        loop {
            if out.capacity() - out.len() < 4096 {
                out.reserve(16384);
            }
            let before_out = self.decompressor.total_out();
            let status = self
                .decompressor
                .decompress_vec(&[], &mut out, FlushDecompress::Sync)
                .map_err(|e| format!("DEFLATE decompress flush error: {e}"))?;
            if status == Status::StreamEnd {
                self.decompressor.reset(false);
                break;
            }
            if self.decompressor.total_out() == before_out {
                break;
            }
        }

        if self.server_no_context_takeover {
            self.decompressor.reset(false);
        }
        Ok(out)
    }

    fn poll_incoming(&mut self) -> Result<Option<WsIncoming>, String> {
        let eof = self.pump_socket()?;
        while let Some(frame) = self.try_pop_frame() {
            match frame.opcode {
                0x8 => {
                    let _ = self.send_raw_frame(0x8, false, &[]);
                    return Ok(Some(WsIncoming::Closed));
                }
                0x9 => {
                    let _ = self.send_raw_frame(0xA, false, &frame.payload);
                }
                0xA => {}
                0x1 | 0x2 => {
                    self.frag_buf = frame.payload;
                    self.frag_opcode = Some(frame.opcode);
                    self.frag_compressed = frame.rsv1 && self.deflate_enabled;
                    if frame.fin {
                        let raw_msg = std::mem::take(&mut self.frag_buf);
                        let is_comp = self.frag_compressed;
                        self.frag_opcode = None;
                        self.frag_compressed = false;
                        let bytes = if is_comp {
                            self.decompress_message(raw_msg)?
                        } else {
                            raw_msg
                        };
                        let txt = String::from_utf8(bytes)
                            .map_err(|e| format!("Invalid UTF-8 in WS frame: {e}"))?;
                        return Ok(Some(WsIncoming::Text(txt)));
                    }
                }
                0x0 => {
                    if self.frag_opcode.is_some() {
                        self.frag_buf.extend_from_slice(&frame.payload);
                        if frame.fin {
                            let raw_msg = std::mem::take(&mut self.frag_buf);
                            let is_comp = self.frag_compressed;
                            self.frag_opcode = None;
                            self.frag_compressed = false;
                            let bytes = if is_comp {
                                self.decompress_message(raw_msg)?
                            } else {
                                raw_msg
                            };
                            let txt = String::from_utf8(bytes)
                                .map_err(|e| format!("Invalid UTF-8 in fragmented WS frame: {e}"))?;
                            return Ok(Some(WsIncoming::Text(txt)));
                        }
                    }
                }
                _ => {}
            }
        }
        if eof {
            return Ok(Some(WsIncoming::Closed));
        }
        Ok(None)
    }
}

fn try_open_ws(server: &str) -> Result<WsClient, String> {
    let trimmed = server.trim();
    // Retry once automatically after 900ms in case a hosted `archipelago.gg` room is waking up from hibernation!
    for attempt in 0..2 {
        if attempt > 0 {
            thread::sleep(Duration::from_millis(900));
        }
        if trimmed.starts_with("ws://") || trimmed.starts_with("wss://") {
            let parsed = Url::parse(trimmed).map_err(|e| e.to_string())?;
            match WsClient::connect_url(&parsed) {
                Ok(ws) => return Ok(ws),
                Err(e) if attempt == 1 => return Err(e),
                Err(_) => continue,
            }
        } else {
            for scheme in ["wss://", "ws://"] {
                let candidate = format!("{scheme}{trimmed}");
                if let Ok(parsed) = Url::parse(&candidate) {
                    if let Ok(ws) = WsClient::connect_url(&parsed) {
                        return Ok(ws);
                    }
                }
            }
        }
    }
    Err(format!("Could not connect via WSS or WS to {trimmed}"))
}

fn sanitize_field(s: &str) -> String {
    s.replace(['\t', '\r', '\n'], " ")
}

fn worker_loop(cmd_rx: Receiver<ClientCommand>, evt_tx: Sender<String>) {
    let mut active_ws: Option<WsClient> = None;
    let mut pending_slot = String::new();
    let mut pending_password = String::new();
    let mut current_seed = String::new();
    let mut player_names: HashMap<i64, String> = HashMap::new();

    loop {
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                ClientCommand::Connect {
                    server,
                    slot,
                    password,
                } => {
                    if let Some(mut old) = active_ws.take() {
                        old.close();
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
                        old.close();
                    }
                    let _ = evt_tx.send("STATUS\tdisconnected\tManual disconnect".to_string());
                }
                ClientCommand::SendChecks(ids) => {
                    if let Some(ws) = active_ws.as_mut() {
                        let payload = json!([{
                            "cmd": "LocationChecks",
                            "locations": ids,
                        }]);
                        let _ = ws.send_text(&payload.to_string());
                    }
                }
                ClientCommand::SendGoal => {
                    if let Some(ws) = active_ws.as_mut() {
                        // ClientStatus::CLIENT_GOAL = 30
                        let payload = json!([{
                            "cmd": "StatusUpdate",
                            "status": 30,
                        }]);
                        let _ = ws.send_text(&payload.to_string());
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
                        let _ = ws.send_text(&payload.to_string());
                    }
                }
            }
        }

        let mut drop_socket = false;
        if let Some(ws) = active_ws.as_mut() {
            loop {
                match ws.poll_incoming() {
                    Ok(Some(WsIncoming::Text(txt))) => {
                        handle_ap_packet(
                            ws,
                            &txt,
                            &pending_slot,
                            &pending_password,
                            &mut current_seed,
                            &mut player_names,
                            &evt_tx,
                        );
                    }
                    Ok(Some(WsIncoming::Closed)) => {
                        let _ =
                            evt_tx.send("STATUS\tdisconnected\tServer closed connection".to_string());
                        drop_socket = true;
                        break;
                    }
                    Ok(None) => break,
                    Err(err) => {
                        crate::file_log(&format!("[AP] Socket error: {err}"));
                        let _ = evt_tx.send(format!("STATUS\tdisconnected\t{}", sanitize_field(&err)));
                        drop_socket = true;
                        break;
                    }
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
    ws: &mut WsClient,
    txt: &str,
    slot: &str,
    password: &str,
    current_seed: &mut String,
    player_names: &mut HashMap<i64, String>,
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
                *current_seed = pkt
                    .get("seed_name")
                    .and_then(Value::as_str)
                    .unwrap_or("local")
                    .to_string();
                player_names.clear();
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
                let _ = ws.send_text(&connect_pkt.to_string());
            }
            "Connected" => {
                crate::file_log("[AP] Successfully authenticated with Archipelago server!");
                player_names.clear();
                if let Some(players) = pkt.get("players").and_then(Value::as_array) {
                    for p in players {
                        if let Some(pid) = p.get("slot").and_then(Value::as_i64) {
                            let alias = p
                                .get("alias")
                                .and_then(Value::as_str)
                                .or_else(|| p.get("name").and_then(Value::as_str))
                                .unwrap_or("Player");
                            player_names.insert(pid, alias.to_string());
                        }
                    }
                }

                let _ = evt_tx.send(format!(
                    "ROOM\t{}\t{}",
                    sanitize_field(current_seed),
                    sanitize_field(slot)
                ));

                let sd = pkt.get("slot_data");
                let lights_goal = sd
                    .and_then(|v| v.get("lights_for_showdown"))
                    .and_then(Value::as_i64)
                    .unwrap_or(180);
                let b_flag = |key: &str, default_val: bool| -> i32 {
                    let b = sd
                        .and_then(|v| v.get(key))
                        .and_then(|v| v.as_bool().or_else(|| v.as_i64().map(|n| n != 0)))
                        .unwrap_or(default_val);
                    if b { 1 } else { 0 }
                };
                let rand_powerups = b_flag("randomize_powerups", true);
                let rand_slots = b_flag("randomize_item_slots", true);
                let inc_demands = b_flag("include_boss_demands", true);
                let death_link = b_flag("death_link", false);
                let rand_events = b_flag("randomize_events", false);
                let inc_fan_ranks = b_flag("include_fan_ranks", true);
                let inc_fan_demands = b_flag("include_fan_demands", true);
                let tier_step_div = sd
                    .and_then(|v| v.get("tier_step_divisor"))
                    .and_then(Value::as_i64)
                    .unwrap_or(8)
                    .clamp(8, 9);
                let bosses_goal = sd
                    .and_then(|v| v.get("bosses_for_showdown"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    .clamp(0, 8);
                let boss_checks = sd
                    .and_then(|v| v.get("boss_check_count"))
                    .and_then(Value::as_i64)
                    .unwrap_or(1);
                let mystery_pickups = sd
                    .and_then(|v| v.get("mystery_pickups"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    .clamp(0, 2);
                let skip_tutorials = b_flag("skip_tutorials", true);
                let starter_car = sd
                    .and_then(|v| v.get("starter_car"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let event_order_csv = sd
                    .and_then(|v| v.get("event_order"))
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_i64)
                            .map(|n| n.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    })
                    .unwrap_or_default();

                if death_link == 0 {
                    let upd = json!([{
                        "cmd": "ConnectUpdate",
                        "tags": ["AP"]
                    }]);
                    let _ = ws.send_text(&upd.to_string());
                }

                let _ = evt_tx.send(format!(
                    "SLOT_CFG\t{lights_goal}\t{rand_powerups}\t{rand_slots}\t{inc_demands}\t{death_link}\t{rand_events}\t{}\t{inc_fan_ranks}\t{inc_fan_demands}\t{}\t{tier_step_div}\t{bosses_goal}\t{boss_checks}\t{mystery_pickups}\t{skip_tutorials}",
                    sanitize_field(starter_car),
                    sanitize_field(&event_order_csv),
                ));

                if let Some(checked) = pkt.get("checked_locations").and_then(Value::as_array) {
                    for loc in checked {
                        if let Some(id) = loc.as_i64() {
                            let _ = evt_tx.send(format!("CHECKED\t{id}"));
                        }
                    }
                }
                let slot_data_str = sd
                    .map(Value::to_string)
                    .unwrap_or_else(|| "{}".to_string());
                let _ = evt_tx.send(format!(
                    "STATUS\tconnected\t{}",
                    sanitize_field(&slot_data_str)
                ));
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
                        let sender_name = player_names
                            .get(&sender_slot)
                            .cloned()
                            .unwrap_or_else(|| format!("Player {sender_slot}"));
                        let flags = item.get("flags").and_then(Value::as_i64).unwrap_or(0);
                        let idx = start_idx + (offset as i64);
                        let _ = evt_tx.send(format!(
                            "ITEM\t{idx}\t{item_id}\t{}\t{flags}",
                            sanitize_field(&sender_name)
                        ));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deflate_roundtrip_multi_message_context_takeover() {
        let mut comp = Compress::new(Compression::fast(), false);
        let mut decomp = Decompress::new(false);

        for idx in 0..5 {
            let msg = format!(
                r#"[{{"cmd":"ReceivedItems","index":{idx},"items":[{{"item":21100001,"location":21111011,"player":1,"flags":1}}]}}]"#
            );
            let raw = msg.as_bytes();
            let mut cbuf = Vec::with_capacity(raw.len() + 64);
            comp.compress_vec(raw, &mut cbuf, FlushCompress::Sync).unwrap();
            assert!(cbuf.ends_with(&[0x00, 0x00, 0xFF, 0xFF]));
            cbuf.truncate(cbuf.len() - 4);

            // Simulate RFC 7692 receiver appending sync trailer
            cbuf.extend_from_slice(&[0x00, 0x00, 0xFF, 0xFF]);
            let mut dbuf = Vec::with_capacity(raw.len() + 128);
            decomp
                .decompress_vec(&cbuf, &mut dbuf, FlushDecompress::Sync)
                .unwrap();
            assert_eq!(String::from_utf8(dbuf).unwrap(), msg);
        }
    }

    #[test]
    fn ws_client_loopback_permessage_deflate_handshake_and_frames() {
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let server_handle = thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut req_buf = [0u8; 2048];
            let n = sock.read(&mut req_buf).unwrap();
            let req_str = String::from_utf8_lossy(&req_buf[..n]);
            assert!(req_str.to_ascii_lowercase().contains("permessage-deflate"));

            // Send 101 Switching Protocols negotiating permessage-deflate + immediately followed by
            // a compressed RFC 7692 text frame (`FIN | RSV1 | Text = 0xC1`) in the very same write!
            let room_json = br#"[{"cmd":"RoomInfo","seed_name":"12345","compressed":true}]"#;
            let mut comp = Compress::new(Compression::fast(), false);
            let mut c_payload = Vec::with_capacity(128);
            comp.compress_vec(room_json, &mut c_payload, FlushCompress::Sync)
                .unwrap();
            c_payload.truncate(c_payload.len() - 4);

            let mut resp = b"HTTP/1.1 101 Switching Protocols\r\n\
                Upgrade: websocket\r\n\
                Connection: Upgrade\r\n\
                Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\
                Sec-WebSocket-Extensions: permessage-deflate\r\n\r\n"
                .to_vec();
            resp.push(0xC1); // FIN=1, RSV1=1, Opcode=1 (Text)
            resp.push(c_payload.len() as u8);
            resp.extend_from_slice(&c_payload);
            sock.write_all(&resp).unwrap();

            // Read compressed client message (>96 bytes) back from WsClient
            let mut cframe = [0u8; 512];
            let cn = sock.read(&mut cframe).unwrap();
            assert!(cn > 6);
            assert_eq!(cframe[0], 0xC1); // FIN=1, RSV1=1, Text
            let masked = (cframe[1] & 0x80) != 0;
            assert!(masked);
            let plen = (cframe[1] & 0x7F) as usize;
            let mask = &cframe[2..6];
            let mut body: Vec<u8> = cframe[6..6 + plen]
                .iter()
                .enumerate()
                .map(|(i, b)| b ^ mask[i & 3])
                .collect();
            body.extend_from_slice(&[0x00, 0x00, 0xFF, 0xFF]);
            let mut decomp = Decompress::new(false);
            let mut out = Vec::with_capacity(256);
            decomp
                .decompress_vec(&body, &mut out, FlushDecompress::Sync)
                .unwrap();
            let text = String::from_utf8(out).unwrap();
            assert!(text.contains(r#""cmd":"Connect""#));
        });

        let url = Url::parse(&format!("ws://127.0.0.1:{}/", addr.port())).unwrap();
        let mut client = WsClient::connect_url(&url).unwrap();
        assert!(client.deflate_enabled);

        let incoming = client.poll_incoming().unwrap();
        match incoming {
            Some(WsIncoming::Text(txt)) => assert!(txt.contains(r#""cmd":"RoomInfo""#)),
            _ => panic!("Expected compressed RoomInfo frame"),
        }

        let connect_json = r#"[{"cmd":"Connect","game":"Blur","name":"Player1","password":"","items_handling":7,"tags":["AP","DeathLink"],"slot_data":true}]"#;
        client.send_text(connect_json).unwrap();
        server_handle.join().unwrap();
    }
}
