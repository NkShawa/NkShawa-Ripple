//! LAN cross-device library sync with explicit two-sided consent.
//!
//! Security & privacy invariants:
//! - Only operates on private IPv4 LAN addresses with a short-lived one-time pairing code.
//! - Uses `backup::BackupEnvelope` (allowlisted library/UI data ONLY — zero tokens/cookies/sessions).
//! - Incoming proposals are NEVER applied automatically: they sit in a pending queue until
//!   the local user explicitly approves `proposal_id` after reviewing the diff summary.

use crate::backup::{
    assert_no_secrets, seal_envelope, verify_envelope, BackupEnvelope, BackupPayload,
    RestorePreview,
};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream, UdpSocket},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

const MAX_BODY_BYTES: usize = 4 * 1024 * 1024; // 4 MiB cap
const SESSION_TTL: Duration = Duration::from_secs(600);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PendingProposal {
    pub proposal_id: String,
    pub peer_device: String,
    pub preview: RestorePreview,
    #[serde(skip)]
    pub envelope: Option<BackupEnvelope>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SyncSessionInfo {
    pub url: String,
    pub code: String,
    pub expires_in_secs: u64,
}

#[derive(Default)]
struct SharedSyncState {
    outbound: Option<BackupEnvelope>,
    allow_pull: bool,
    pending: Option<PendingProposal>,
}

pub struct SyncManager {
    live: Mutex<Option<Arc<AtomicBool>>>,
    shared: Arc<Mutex<SharedSyncState>>,
}

impl Default for SyncManager {
    fn default() -> Self {
        Self {
            live: Mutex::new(None),
            shared: Arc::new(Mutex::new(SharedSyncState::default())),
        }
    }
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    rand::RngCore::fill_bytes(&mut rand::rng(), &mut buf);
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

/// Queue an incoming sync envelope for explicit user consent (never auto-applies).
pub fn stage_incoming_proposal(
    raw_json: &[u8],
    pending_slot: &mut Option<PendingProposal>,
) -> Result<PendingProposal, String> {
    if raw_json.len() > MAX_BODY_BYTES {
        return Err("Sync payload too large".into());
    }
    let val: serde_json::Value =
        serde_json::from_slice(raw_json).map_err(|e| format!("Invalid sync JSON: {e}"))?;
    assert_no_secrets(&val)?;
    let env: BackupEnvelope =
        serde_json::from_value(val).map_err(|e| format!("Invalid sync envelope: {e}"))?;
    let preview = verify_envelope(&env)?;
    let proposal = PendingProposal {
        proposal_id: random_hex(6),
        peer_device: if preview.device_name.is_empty() {
            "Peer Device".into()
        } else {
            preview.device_name.clone()
        },
        preview,
        envelope: Some(env),
    };
    *pending_slot = Some(proposal.clone());
    Ok(proposal)
}

impl SyncManager {
    pub fn is_active(&self) -> bool {
        self.live
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|f| f.load(Ordering::Relaxed)))
            .unwrap_or(false)
    }

    pub fn stop(&self) {
        if let Ok(mut slot) = self.live.lock() {
            if let Some(flag) = slot.take() {
                flag.store(false, Ordering::Relaxed);
            }
        }
        if let Ok(mut sh) = self.shared.lock() {
            sh.allow_pull = false;
            sh.outbound = None;
        }
    }

    /// Start an explicit, time-limited LAN sync listener.
    /// `allow_pull` controls whether the paired peer is allowed to read our sanitized snapshot.
    pub fn start(
        &self,
        local_payload: BackupPayload,
        allow_pull: bool,
    ) -> Result<SyncSessionInfo, String> {
        self.stop();
        let envelope = seal_envelope(local_payload)?;
        let udp = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
        udp.connect("192.0.2.1:80").map_err(|e| e.to_string())?;
        let ip: Ipv4Addr = match udp.local_addr().map_err(|e| e.to_string())?.ip() {
            std::net::IpAddr::V4(v) if v.is_private() => v,
            _ => return Err("Private IPv4 LAN required for device sync".into()),
        };
        let listener = TcpListener::bind(SocketAddrV4::new(ip, 0)).map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let host = listener
            .local_addr()
            .map_err(|e| e.to_string())?
            .to_string();
        let code = random_hex(6);
        let live = Arc::new(AtomicBool::new(true));

        {
            let mut sh = self.shared.lock().map_err(|_| "Sync lock poisoned")?;
            sh.outbound = Some(envelope);
            sh.allow_pull = allow_pull;
            sh.pending = None;
        }
        {
            let mut slot = self.live.lock().map_err(|_| "Sync lock poisoned")?;
            *slot = Some(live.clone());
        }

        let shared = self.shared.clone();
        let token = code.clone();
        let host_clone = host.clone();
        let live_flag = live.clone();
        let active_conns = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        std::thread::spawn(move || {
            let started = Instant::now();
            while live_flag.load(Ordering::Relaxed) && started.elapsed() < SESSION_TTL {
                if let Ok((stream, std::net::SocketAddr::V4(addr))) = listener.accept() {
                    if addr.ip().is_private() && active_conns.load(Ordering::Relaxed) < 4 {
                        active_conns.fetch_add(1, Ordering::Relaxed);
                        let host_c = host_clone.clone();
                        let token_c = token.clone();
                        let shared_c = shared.clone();
                        let live_c = live_flag.clone();
                        let conns_c = active_conns.clone();
                        let _ = std::thread::spawn(move || {
                            struct Guard(Arc<std::sync::atomic::AtomicUsize>);
                            impl Drop for Guard {
                                fn drop(&mut self) {
                                    self.0.fetch_sub(1, Ordering::Relaxed);
                                }
                            }
                            let _g = Guard(conns_c);
                            handle_conn(stream, &host_c, &token_c, &shared_c, &live_c);
                        });
                    }
                }
                std::thread::sleep(Duration::from_millis(60));
            }
            live_flag.store(false, Ordering::Relaxed);
        });

        Ok(SyncSessionInfo {
            url: format!("http://{host}"),
            code,
            expires_in_secs: SESSION_TTL.as_secs(),
        })
    }

    /// Inspect any pending incoming sync proposal awaiting user consent.
    pub fn pending_proposal(&self) -> Option<PendingProposal> {
        self.shared
            .lock()
            .ok()
            .and_then(|g| g.pending.clone())
    }

    /// Explicitly approve a pending sync proposal by ID and return its verified payload.
    pub fn approve_proposal(&self, proposal_id: &str) -> Result<BackupPayload, String> {
        let mut sh = self.shared.lock().map_err(|_| "Sync lock poisoned")?;
        let Some(p) = sh.pending.as_ref() else {
            return Err("No pending sync proposal".into());
        };
        if !constant_time_eq(&p.proposal_id, proposal_id) {
            return Err("Proposal ID mismatch — explicit consent required".into());
        }
        let taken = sh.pending.take().unwrap();
        let env = taken.envelope.ok_or("Missing envelope")?;
        verify_envelope(&env)?;
        Ok(env.payload)
    }

    /// Explicitly reject and discard a pending sync proposal.
    pub fn reject_proposal(&self) -> bool {
        self.shared
            .lock()
            .ok()
            .map(|mut g| g.pending.take().is_some())
            .unwrap_or(false)
    }
}

fn handle_conn(
    mut stream: TcpStream,
    host: &str,
    token: &str,
    shared: &Arc<Mutex<SharedSyncState>>,
    live: &Arc<AtomicBool>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let mut header_end = None;
    let mut content_len = 0usize;
    let mut method_path: Option<(String, String)> = None;

    while buf.len() < MAX_BODY_BYTES + 8192 {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if header_end.is_none() {
                    if buf.len() > 8192 {
                        return;
                    }
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        header_end = Some(pos + 4);
                        let head = String::from_utf8_lossy(&buf[..pos]);
                        let mut lines = head.split("\r\n");
                        let Some(req_line) = lines.next() else {
                            return;
                        };
                        let mut parts = req_line.split_whitespace();
                        let (Some(m), Some(p)) = (parts.next(), parts.next()) else {
                            return;
                        };
                        let fields: Vec<_> = lines.filter_map(|l| l.split_once(':')).collect();
                        let hdr = |key: &str| {
                            fields
                                .iter()
                                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                                .map(|(_, v)| v.trim())
                        };
                        if hdr("host") != Some(host)
                            || !hdr("x-nkshawa-sync")
                                .is_some_and(|t| constant_time_eq(t, token))
                        {
                            let _ = write!(
                                stream,
                                "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            );
                            return;
                        }
                        if let Some(cl) = hdr("content-length") {
                            content_len = cl.parse().unwrap_or(0);
                        }
                        method_path = Some((m.to_string(), p.to_string()));
                    }
                }
                if let Some(he) = header_end {
                    if content_len > MAX_BODY_BYTES {
                        return;
                    }
                    if buf.len() >= he + content_len {
                        break;
                    }
                }
            }
        }
    }

    let (Some(he), Some((method, path))) = (header_end, method_path) else {
        return;
    };
    if !live.load(Ordering::Relaxed) {
        return;
    }

    match (method.as_str(), path.as_str()) {
        ("GET", "/sync/export") => {
            let body = shared
                .lock()
                .ok()
                .and_then(|g| if g.allow_pull { g.outbound.clone() } else { None })
                .and_then(|env| serde_json::to_string(&env).ok());
            if let Some(json_body) = body {
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json_body}",
                    json_body.len()
                );
            } else {
                let _ = write!(
                    stream,
                    "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
            }
        }
        ("POST", "/sync/propose") => {
            let body = &buf[he..buf.len().min(he + content_len)];
            let res = shared
                .lock()
                .map_err(|_| "Sync busy".to_string())
                .and_then(|mut g| stage_incoming_proposal(body, &mut g.pending));
            match res {
                Ok(proposal) => {
                    let resp = serde_json::json!({
                        "status": "awaiting_consent",
                        "proposal_id": proposal.proposal_id,
                        "preview": proposal.preview
                    })
                    .to_string();
                    let _ = write!(
                        stream,
                        "HTTP/1.1 202 Accepted\r\nContent-Type: application/json; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp}",
                        resp.len()
                    );
                }
                Err(msg) => {
                    let resp = serde_json::json!({"error": msg}).to_string();
                    let _ = write!(
                        stream,
                        "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp}",
                        resp.len()
                    );
                }
            }
        }
        _ => {
            let _ = write!(
                stream,
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::{BackupTrack, BACKUP_VERSION};
    use serde_json::json;

    #[test]
    fn requires_explicit_consent_and_rejects_wrong_proposal_id() {
        let mgr = SyncManager::default();
        let payload = BackupPayload {
            version: BACKUP_VERSION,
            device_name: "Laptop-Linux".into(),
            saved: vec![BackupTrack {
                id: "track1".into(),
                kind: "song".into(),
                title: "Echo".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let env = seal_envelope(payload).unwrap();
        let bytes = serde_json::to_vec(&env).unwrap();

        let staged = {
            let mut sh = mgr.shared.lock().unwrap();
            stage_incoming_proposal(&bytes, &mut sh.pending).unwrap()
        };
        assert_eq!(staged.peer_device, "Laptop-Linux");
        assert!(!staged.preview.contains_credentials);
        assert!(mgr.pending_proposal().is_some());

        // Wrong ID must NOT approve
        assert!(mgr.approve_proposal("wrong-id").is_err());
        assert!(mgr.pending_proposal().is_some());

        // Explicit approval with exact ID succeeds once and clears pending slot
        let approved = mgr.approve_proposal(&staged.proposal_id).unwrap();
        assert_eq!(approved.device_name, "Laptop-Linux");
        assert_eq!(approved.saved.len(), 1);
        assert!(mgr.pending_proposal().is_none());
    }

    #[test]
    fn rejects_proposal_containing_tokens_or_sessions() {
        let mut pending = None;
        let bad_json = json!({
            "format": "nkshawa-backup",
            "version": 1,
            "sha256": "deadbeef",
            "payload": {
                "device_name": "Peer",
                "session_token": "leaked"
            }
        });
        let bytes = serde_json::to_vec(&bad_json).unwrap();
        let err = stage_incoming_proposal(&bytes, &mut pending).unwrap_err();
        assert!(err.contains("Blocked sensitive field"));
        assert!(pending.is_none());
    }

    #[test]
    fn reject_proposal_clears_pending_state() {
        let mgr = SyncManager::default();
        let env = seal_envelope(BackupPayload::default()).unwrap();
        let bytes = serde_json::to_vec(&env).unwrap();
        {
            let mut sh = mgr.shared.lock().unwrap();
            stage_incoming_proposal(&bytes, &mut sh.pending).unwrap();
        }
        assert!(mgr.reject_proposal());
        assert!(mgr.pending_proposal().is_none());
        assert!(!mgr.reject_proposal());
    }

    #[test]
    fn push_validates_private_ipv4_and_pairing_code() {
        assert!(push("not-a-pair", BackupPayload::default()).is_err());
        assert!(push("8.8.8.8:8080 aabbccddeeff", BackupPayload::default()).is_err());
        assert!(push("192.168.1.10:8080 short", BackupPayload::default()).is_err());
        assert!(push("192.168.1.10:8080 zzzzzzzzzzzz", BackupPayload::default()).is_err());
    }
}

/// Fetch a preview from an explicitly paired private IPv4 endpoint. No redirects.
pub fn pull(pair:&str)->Result<crate::backup::BackupEnvelope,String>{
    let (host,code)=pair.trim().split_once(' ').ok_or("Enter address and code")?;
    let addr=host.parse::<SocketAddrV4>().map_err(|_|"Invalid address")?;
    if !addr.ip().is_private() || code.len()!=12 || !code.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Invalid pairing".into())}
    let timeout=Duration::from_secs(5);
    let mut conn=TcpStream::connect_timeout(&addr.into(),timeout).map_err(|e|e.to_string())?;
    conn.set_read_timeout(Some(timeout)).map_err(|e|e.to_string())?;
    conn.set_write_timeout(Some(timeout)).map_err(|e|e.to_string())?;
    write!(conn,"GET /sync/export HTTP/1.1\r\nHost: {addr}\r\nX-NkShawa-Sync: {code}\r\nConnection: close\r\n\r\n").map_err(|e|e.to_string())?;
    let mut msg=Vec::new();
    conn.take((MAX_BODY_BYTES+1024) as u64).read_to_end(&mut msg).map_err(|e|e.to_string())?;
    if !msg.starts_with(b"HTTP/1.1 200 "){return Err("Pairing failed".into())}
    let offset=msg.windows(4).position(|w|w==b"\r\n\r\n").ok_or("Invalid reply")?+4;
    let env=serde_json::from_slice(&msg[offset..]).map_err(|e|e.to_string())?;
    crate::backup::verify_envelope(&env)?;
    Ok(env)
}

/// Send an explicit-consent sync proposal to a paired private IPv4 LAN device (never transfers tokens).
pub fn push(pair: &str, payload: BackupPayload) -> Result<String, String> {
    let (host, code) = pair.trim().split_once(' ').ok_or("Enter address and code")?;
    let addr = host.parse::<SocketAddrV4>().map_err(|_| "Invalid address")?;
    if !addr.ip().is_private() || code.len() != 12 || !code.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid pairing".into());
    }
    let env = seal_envelope(payload)?;
    let body = serde_json::to_vec(&env).map_err(|e| e.to_string())?;
    if body.len() > MAX_BODY_BYTES {
        return Err("Sync payload too large".into());
    }
    let timeout = Duration::from_secs(5);
    let mut conn = TcpStream::connect_timeout(&addr.into(), timeout).map_err(|e| e.to_string())?;
    conn.set_read_timeout(Some(timeout)).map_err(|e| e.to_string())?;
    conn.set_write_timeout(Some(timeout)).map_err(|e| e.to_string())?;
    write!(
        conn,
        "POST /sync/propose HTTP/1.1\r\nHost: {addr}\r\nX-NkShawa-Sync: {code}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .map_err(|e| e.to_string())?;
    conn.write_all(&body).map_err(|e| e.to_string())?;
    let mut msg = Vec::new();
    conn.take(65536).read_to_end(&mut msg).map_err(|e| e.to_string())?;
    if !msg.starts_with(b"HTTP/1.1 202 ") {
        return Err("Peer rejected sync proposal".into());
    }
    let offset = msg
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("Invalid reply")?
        + 4;
    let resp: serde_json::Value =
        serde_json::from_slice(&msg[offset..]).unwrap_or_default();
    Ok(resp["proposal_id"]
        .as_str()
        .unwrap_or("awaiting_consent")
        .to_string())
}
