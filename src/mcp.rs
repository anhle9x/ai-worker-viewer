//! AI Worker Viewer: a Model Context Protocol bridge for the controlling side (phase A).
//!
//! `AIWorkerViewer --mcp` speaks MCP (JSON-RPC 2.0, one message per line) on stdin/stdout, so an
//! AI client on the admin's computer can start it as a local tool server. It answers
//! `initialize` and `tools/list` itself and forwards each `tools/call` over the user-only `_mcp`
//! IPC socket to the Viewer window that holds the remote session. Nothing listens on a network
//! port.
//!
//! Phase A only reads and talks: `session_status`, `screenshot`, `send_chat`. The admin must turn
//! the assistant on for each session first (`set_session_enabled`); it turns itself off after
//! `ENABLE_FOR` or when the session closes. The admin may have several sessions open at once,
//! each with the assistant on: `session_status` lists them, and the other tools take `peer_id`. Each call is appended to `mcp-actions.jsonl` in the log
//! folder, without the image or the chat text.

use crate::ipc::{self, Data};
use hbb_common::{
    base64::Engine as _,
    config::Config,
    futures::StreamExt as _,
    log, tokio,
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::Write as _,
    sync::{mpsc, Mutex},
    time::{Duration, Instant},
};

pub const IPC_POSTFIX: &str = "_mcp";
const PROTOCOL_VERSION: &str = "2025-06-18";
const ENABLE_FOR: Duration = Duration::from_secs(15 * 60);
const SCREENSHOT_TIMEOUT: Duration = Duration::from_secs(10);
const SCREENSHOT_MIN_GAP: Duration = Duration::from_secs(1);
const MAX_CALLS_PER_ENABLE: u32 = 200;
const MAX_CHAT_CHARS: usize = 500;
const MAX_LINE_BYTES: usize = 1 << 20;
const SCREENSHOT_SID_PREFIX: &str = "mcp-";

/// Messages shown to the AI client. They are English because the client is a model.
const ERR_NOT_RUNNING: &str = "AI Worker Viewer is not running, or no remote session is open.";
const ERR_NOT_ENABLED: &str =
    "The AI assistant is off for this session. Ask the admin to turn it on in the session toolbar.";
const ERR_NONE_ENABLED: &str =
    "The AI assistant is not on for any session. Ask the admin to turn it on in the toolbar of each session to work on.";

// ------------------------------------------------------------------------------------------
// Tool definitions and JSON-RPC handling (no I/O, unit-tested)
// ------------------------------------------------------------------------------------------

pub fn tool_specs() -> Value {
    json!([
        {
            "name": "session_status",
            "description": "List the remote sessions the admin has open with the AI assistant on: for each, peer ID, peer OS and number of displays. Several computers can be on at once.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}
        },
        {
            "name": "screenshot",
            "description": "Capture one display of a remote computer as a PNG image. At most one per second per computer. Give peer_id when more than one session is on.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "peer_id": {"type": "string", "description": "The computer's ID from session_status; optional when only one session is on"},
                    "display": {"type": "integer", "minimum": 0, "description": "Display index, default 0"}
                },
                "additionalProperties": false
            }
        },
        {
            "name": "send_chat",
            "description": "Send a chat message that the person at a remote computer sees in the session chat. Up to 500 characters. Give peer_id when more than one session is on.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "peer_id": {"type": "string", "description": "The computer's ID from session_status; optional when only one session is on"},
                    "text": {"type": "string", "minLength": 1, "maxLength": MAX_CHAT_CHARS}
                },
                "required": ["text"],
                "additionalProperties": false
            }
        }
    ])
}

/// The result of one tool call, before it is wrapped as MCP content.
#[derive(Debug, Clone, PartialEq)]
pub enum ToolOutput {
    Text(String),
    Png(Vec<u8>),
}

/// What a `tools/call` needs from the Viewer. The bridge forwards calls; tests use a fake.
pub trait Backend {
    fn call(&self, name: &str, args: &Value) -> Result<ToolOutput, String>;
}

fn rpc_result(id: &Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

fn rpc_error(id: &Value, code: i64, message: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}).to_string()
}

pub fn tool_result(out: Result<ToolOutput, String>) -> Value {
    match out {
        Ok(ToolOutput::Text(t)) => json!({"content": [{"type": "text", "text": t}]}),
        Ok(ToolOutput::Png(png)) => json!({"content": [{
            "type": "image",
            "mimeType": "image/png",
            "data": hbb_common::base64::engine::general_purpose::STANDARD.encode(png),
        }]}),
        Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
    }
}

/// Handle one JSON-RPC line. Returns the response line, or `None` for a notification.
pub fn handle_line(line: &str, backend: &dyn Backend) -> Option<String> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => return Some(rpc_error(&Value::Null, -32700, "Parse error")),
    };
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let Some(id) = id else {
        return None; // notifications such as notifications/initialized
    };
    match method {
        "initialize" => Some(rpc_result(
            &id,
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "ai-worker-viewer", "version": crate::VERSION},
                "instructions": "Tools act on the remote sessions the admin has open in AI Worker Viewer with the assistant on; there may be several computers at once, so call session_status first and pass peer_id. The person at each computer accepted the session; be careful, explain what you see, and ask the admin before suggesting anything risky."
            }),
        )),
        "ping" => Some(rpc_result(&id, json!({}))),
        "tools/list" => Some(rpc_result(&id, json!({"tools": tool_specs()}))),
        "tools/call" => {
            let params = msg.get("params").cloned().unwrap_or(Value::Null);
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Some(rpc_error(&id, -32602, "Missing tool name"));
            };
            if !tool_specs()
                .as_array()
                .map(|a| a.iter().any(|t| t["name"] == name))
                .unwrap_or(false)
            {
                return Some(rpc_error(&id, -32602, &format!("Unknown tool: {name}")));
            }
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            Some(rpc_result(&id, tool_result(backend.call(name, &args))))
        }
        _ => Some(rpc_error(&id, -32601, &format!("Method not found: {method}"))),
    }
}

/// Check and normalise the arguments of a call. Shared by the Viewer side, so that a client
/// talking to the socket directly cannot skip it.
pub fn check_args(name: &str, args: &Value) -> Result<CheckedCall, String> {
    let obj = args.as_object().ok_or("Arguments must be an object")?;
    let peer = match obj.get("peer_id") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_str()
                .filter(|p| is_peer_id(p))
                .ok_or("peer_id must be a computer ID from session_status")?
                .to_owned(),
        ),
    };
    match name {
        "session_status" => Ok(CheckedCall::Status),
        "screenshot" => {
            let display = match obj.get("display") {
                None | Some(Value::Null) => 0,
                Some(v) => v
                    .as_i64()
                    .filter(|d| (0..64).contains(d))
                    .ok_or("display must be a small non-negative integer")?
                    as i32,
            };
            Ok(CheckedCall::Screenshot(peer, display))
        }
        "send_chat" => {
            let text = obj
                .get("text")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .ok_or("text is required")?;
            if text.chars().count() > MAX_CHAT_CHARS {
                return Err(format!("text is longer than {MAX_CHAT_CHARS} characters"));
            }
            Ok(CheckedCall::Chat(peer, text.to_owned()))
        }
        _ => Err(format!("Unknown tool: {name}")),
    }
}

#[derive(Debug, PartialEq)]
pub enum CheckedCall {
    Status,
    /// target computer (None: the only session that is on), display
    Screenshot(Option<String>, i32),
    /// target computer (None: the only session that is on), text
    Chat(Option<String>, String),
}

/// A computer ID as the Viewer shows it.
fn is_peer_id(p: &str) -> bool {
    (6..=16).contains(&p.len())
        && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Pick the session a call is for, among those with the assistant on (session id, peer id).
/// Pure, so it is unit-tested.
fn pick_session(on: &[(String, String)], peer: Option<&str>) -> Result<String, String> {
    if on.is_empty() {
        return Err(ERR_NONE_ENABLED.to_owned());
    }
    let ids = || on.iter().map(|(_, p)| p.as_str()).collect::<Vec<_>>().join(", ");
    match peer {
        Some(p) => on
            .iter()
            .find(|(_, q)| q == p)
            .map(|(s, _)| s.clone())
            .ok_or_else(|| format!("The assistant is not on for {p}. Sessions that are on: {}.", ids())),
        None if on.len() == 1 => Ok(on[0].0.clone()),
        None => Err(format!(
            "The assistant is on for several computers: {}. Give peer_id.",
            ids()
        )),
    }
}

// ------------------------------------------------------------------------------------------
// The `--mcp` stdio bridge (runs in its own short-lived process)
// ------------------------------------------------------------------------------------------

struct IpcBackend;

impl Backend for IpcBackend {
    fn call(&self, name: &str, args: &Value) -> Result<ToolOutput, String> {
        let req = json!({"name": name, "arguments": args}).to_string();
        let resp = forward(req).map_err(|e| {
            log::info!("mcp bridge: {e}");
            ERR_NOT_RUNNING.to_owned()
        })?;
        let v: Value = serde_json::from_str(&resp).map_err(|e| e.to_string())?;
        if let Some(e) = v.get("error").and_then(Value::as_str) {
            return Err(e.to_owned());
        }
        if let Some(t) = v.get("text").and_then(Value::as_str) {
            return Ok(ToolOutput::Text(t.to_owned()));
        }
        if let Some(b) = v.get("png").and_then(Value::as_str) {
            return hbb_common::base64::engine::general_purpose::STANDARD
                .decode(b)
                .map(ToolOutput::Png)
                .map_err(|e| e.to_string());
        }
        Err("Unexpected reply from AI Worker Viewer".to_owned())
    }
}

#[tokio::main(flavor = "current_thread")]
async fn forward(req: String) -> hbb_common::ResultType<String> {
    let mut conn = ipc::connect(1000, IPC_POSTFIX).await?;
    conn.send(&Data::Mcp(req)).await?;
    match conn
        .next_timeout(SCREENSHOT_TIMEOUT.as_millis() as u64 + 5000)
        .await?
    {
        Some(Data::Mcp(resp)) => Ok(resp),
        _ => hbb_common::bail!("no reply"),
    }
}

/// Entry point of `--mcp`. Reads requests until stdin closes.
pub fn run_stdio_bridge() {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut line = String::new();
    loop {
        line.clear();
        match std::io::BufRead::read_line(&mut stdin.lock(), &mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        if line.len() > MAX_LINE_BYTES {
            let _ = writeln!(stdout, "{}", rpc_error(&Value::Null, -32600, "Request too large"));
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(resp) = handle_line(trimmed, &IpcBackend) {
            let _ = writeln!(stdout, "{resp}");
            let _ = stdout.flush();
        }
    }
}

// ------------------------------------------------------------------------------------------
// The Viewer side: owns the session, the on/off switch, limits and the action log
// ------------------------------------------------------------------------------------------

struct Grant {
    peer_id: String,
    until: Instant,
    calls: u32,
    last_screenshot: Option<Instant>,
    last_call: Option<Instant>,
}

lazy_static::lazy_static! {
    /// The sessions the admin turned the assistant on for, by session id. Several at once.
    static ref GRANTS: Mutex<HashMap<String, Grant>> = Default::default();
    static ref PENDING_SCREENSHOTS: Mutex<HashMap<String, mpsc::Sender<Result<Vec<u8>, String>>>> =
        Default::default();
    static ref NEXT_SID: Mutex<u64> = Mutex::new(1);
}

/// Called from the session toolbar. Each session has its own switch; others stay as they are.
pub fn set_session_enabled(session_id: &str, on: bool) {
    let mut g = GRANTS.lock().unwrap();
    if !on {
        if let Some(grant) = g.remove(session_id) {
            log_action(&grant.peer_id, "assistant_off", json!({}));
        }
        return;
    }
    let peer_id = session_by_id(session_id)
        .map(|s| s.lc.read().unwrap().get_id().to_owned())
        .unwrap_or_default();
    log_action(&peer_id, "assistant_on", json!({}));
    g.insert(
        session_id.to_owned(),
        Grant {
            peer_id,
            until: Instant::now() + ENABLE_FOR,
            calls: 0,
            last_screenshot: None,
            last_call: None,
        },
    );
}

/// The sessions that are on now, as (session id, peer id); expired ones are dropped.
fn sessions_on() -> Vec<(String, String)> {
    let mut g = GRANTS.lock().unwrap();
    let now = Instant::now();
    let expired: Vec<String> = g
        .iter()
        .filter(|(_, gr)| now >= gr.until)
        .map(|(s, _)| s.clone())
        .collect();
    for s in expired {
        if let Some(gr) = g.remove(&s) {
            log_action(&gr.peer_id, "assistant_expired", json!({}));
        }
    }
    let mut v: Vec<_> = g.iter().map(|(s, gr)| (s.clone(), gr.peer_id.clone())).collect();
    v.sort_by(|a, b| a.1.cmp(&b.1));
    v
}

pub fn is_session_enabled(session_id: &str) -> bool {
    session_state(session_id) != "off"
}

/// For the session window's banner: "off", "on", or "busy" while the assistant made a call in
/// the last few seconds.
pub fn session_state(session_id: &str) -> &'static str {
    let g = GRANTS.lock().unwrap();
    match g.get(session_id) {
        Some(grant) if Instant::now() < grant.until => {
            match grant.last_call {
                Some(t) if t.elapsed() < Duration::from_secs(5) => "busy",
                _ => "on",
            }
        }
        _ => "off",
    }
}

/// Called when a session window closes.
pub fn on_session_closed(session_id: &str) {
    set_session_enabled(session_id, false);
}

fn session_by_id(session_id: &str) -> Option<crate::flutter::FlutterSession> {
    let sid = std::str::FromStr::from_str(session_id).ok()?;
    crate::flutter::sessions::get_session_by_session_id(&sid)
}

/// Hook in the client loop: hand a screenshot reply to a waiting MCP call. Returns true when the
/// reply was ours, so the session window does not show its "save screenshot" dialog.
pub fn take_screenshot_response(sid: &str, data: &[u8], msg: &str) -> bool {
    if !sid.starts_with(SCREENSHOT_SID_PREFIX) {
        return false;
    }
    if let Some(tx) = PENDING_SCREENSHOTS.lock().unwrap().remove(sid) {
        let r = if msg.is_empty() && !data.is_empty() {
            Ok(data.to_vec())
        } else if msg.is_empty() {
            Err("The remote computer sent an empty screenshot".to_owned())
        } else {
            Err(msg.to_owned())
        };
        let _ = tx.send(r);
    }
    true
}

fn reply_text(t: impl Into<String>) -> String {
    json!({"text": t.into()}).to_string()
}

fn reply_err(e: impl Into<String>) -> String {
    json!({"error": e.into()}).to_string()
}

/// Run one forwarded call on the Viewer side. Blocking: run it off the async runtime.
fn serve_call(req: &str) -> String {
    let Ok(v) = serde_json::from_str::<Value>(req) else {
        return reply_err("Bad request");
    };
    let name = v.get("name").and_then(Value::as_str).unwrap_or("");
    let args = v.get("arguments").cloned().unwrap_or(json!({}));
    let call = match check_args(name, &args) {
        Ok(c) => c,
        Err(e) => return reply_err(e),
    };

    if call == CheckedCall::Status {
        return status_of_all();
    }
    let (peer, call) = match call {
        CheckedCall::Screenshot(p, d) => (p, CheckedCall::Screenshot(None, d)),
        CheckedCall::Chat(p, t) => (p, CheckedCall::Chat(None, t)),
        CheckedCall::Status => unreachable!(),
    };

    // Find the session first, and check the request against it before charging any limit,
    // so a call that cannot succeed (wrong display number) does not use up the screenshot slot.
    let session_id = match pick_session(&sessions_on(), peer.as_deref()) {
        Ok(s) => s,
        Err(e) => return reply_err(e),
    };
    let Some(session) = session_by_id(&session_id) else {
        on_session_closed(&session_id);
        return reply_err(ERR_NOT_RUNNING);
    };
    let peer_info = session.lc.read().unwrap().peer_info.clone();
    let Some(pi) = peer_info else {
        return reply_err("The remote session is not connected yet.");
    };
    if let CheckedCall::Screenshot(_, display) = &call {
        if *display as usize >= pi.displays.len() {
            return reply_err(format!(
                "There are {} displays; use 0 to {}.",
                pi.displays.len(),
                pi.displays.len().saturating_sub(1)
            ));
        }
    }

    // Charge the call against the limits of that session's grant, if it is still on.
    let peer_id = {
        let mut g = GRANTS.lock().unwrap();
        let Some(grant) = g.get_mut(&session_id) else {
            return reply_err(ERR_NOT_ENABLED);
        };
        if grant.calls >= MAX_CALLS_PER_ENABLE {
            return reply_err("The call limit for this session is used up. Ask the admin to turn the assistant off and on again.");
        }
        if matches!(call, CheckedCall::Screenshot(..)) {
            if let Some(t) = grant.last_screenshot {
                if t.elapsed() < SCREENSHOT_MIN_GAP {
                    return reply_err("Too many screenshots of this computer: wait one second.");
                }
            }
            grant.last_screenshot = Some(Instant::now());
        }
        grant.calls += 1;
        grant.last_call = Some(Instant::now());
        grant.peer_id.clone()
    };

    match call {
        CheckedCall::Status => unreachable!(),
        CheckedCall::Screenshot(_, display) => {
            let sid = {
                let mut n = NEXT_SID.lock().unwrap();
                *n += 1;
                format!("{SCREENSHOT_SID_PREFIX}{}", *n)
            };
            let (tx, rx) = mpsc::channel();
            PENDING_SCREENSHOTS.lock().unwrap().insert(sid.clone(), tx);
            session.take_screenshot(display, sid.clone());
            let r = rx.recv_timeout(SCREENSHOT_TIMEOUT);
            PENDING_SCREENSHOTS.lock().unwrap().remove(&sid);
            log_action(&peer_id, "screenshot", json!({"display": display, "ok": matches!(r, Ok(Ok(_)))}));
            match r {
                Ok(Ok(png)) => json!({
                    "png": hbb_common::base64::engine::general_purpose::STANDARD.encode(png)
                })
                .to_string(),
                Ok(Err(e)) => reply_err(e),
                Err(_) => reply_err(
                    "The remote computer did not send a screenshot in time (it may be on a UAC prompt or the lock screen).",
                ),
            }
        }
        CheckedCall::Chat(_, text) => {
            log_action(&peer_id, "send_chat", json!({"chars": text.chars().count()}));
            session.send_chat(text);
            reply_text("Sent.")
        }
    }
}

/// `session_status`: every session with the assistant on. Not charged against any limit.
fn status_of_all() -> String {
    let on = sessions_on();
    if on.is_empty() {
        return reply_err(ERR_NONE_ENABLED);
    }
    let mut list = Vec::new();
    for (session_id, peer_id) in on {
        let Some(session) = session_by_id(&session_id) else {
            on_session_closed(&session_id);
            continue;
        };
        let pi = session.lc.read().unwrap().peer_info.clone();
        log_action(&peer_id, "session_status", json!({}));
        list.push(match pi {
            Some(pi) => json!({
                "peer_id": peer_id,
                "peer_platform": pi.platform,
                "displays": pi.displays.len(),
                "current_display": pi.current_display,
            }),
            None => json!({"peer_id": peer_id, "connected": false}),
        });
    }
    if list.is_empty() {
        return reply_err(ERR_NOT_RUNNING);
    }
    reply_text(json!({"sessions": list}).to_string())
}

/// Start the `_mcp` IPC server in the Viewer's UI process. The socket is created user-only
/// (0600) on macOS and Linux by `ipc::new_listener`.
#[tokio::main(flavor = "current_thread")]
pub async fn start_server() {
    let mut incoming = match ipc::new_listener(IPC_POSTFIX).await {
        Ok(i) => i,
        Err(e) => {
            log::warn!("mcp: cannot start the ipc server: {e}");
            return;
        }
    };
    while let Some(stream) = incoming.next().await {
        let Ok(stream) = stream else { continue };
        tokio::spawn(async move {
            let mut conn = ipc::Connection::new(stream);
            while let Ok(Some(data)) = conn.next().await {
                let Data::Mcp(req) = data else { break };
                let resp = tokio::task::spawn_blocking(move || serve_call(&req))
                    .await
                    .unwrap_or_else(|_| reply_err("Internal error"));
                if conn.send(&Data::Mcp(resp)).await.is_err() {
                    break;
                }
            }
        });
    }
}

fn log_action(peer_id: &str, action: &str, extra: Value) {
    let path = Config::log_path().join("mcp-actions.jsonl");
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut line = json!({"ts": ts, "peer_id": peer_id, "action": action});
    if let (Some(o), Some(e)) = (line.as_object_mut(), extra.as_object()) {
        for (k, v) in e {
            o.insert(k.clone(), v.clone());
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(f, "{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake;
    impl Backend for Fake {
        fn call(&self, name: &str, _args: &Value) -> Result<ToolOutput, String> {
            match name {
                "screenshot" => Ok(ToolOutput::Png(vec![1, 2, 3])),
                "send_chat" => Err("off".into()),
                _ => Ok(ToolOutput::Text("ok".into())),
            }
        }
    }

    fn call(line: &str) -> Value {
        serde_json::from_str(&handle_line(line, &Fake).unwrap()).unwrap()
    }

    #[test]
    fn initialize_and_list() {
        let r = call(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#);
        assert_eq!(r["result"]["serverInfo"]["name"], "ai-worker-viewer");
        let r = call(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
        let names: Vec<_> = r["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["session_status", "screenshot", "send_chat"]);
    }

    #[test]
    fn notifications_get_no_reply() {
        assert!(handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#, &Fake).is_none());
    }

    #[test]
    fn tool_results_are_wrapped() {
        let r = call(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"screenshot","arguments":{}}}"#);
        assert_eq!(r["result"]["content"][0]["type"], "image");
        assert_eq!(r["result"]["content"][0]["data"], "AQID");
        let r = call(r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"send_chat","arguments":{"text":"hi"}}}"#);
        assert_eq!(r["result"]["isError"], true);
    }

    #[test]
    fn unknown_tool_and_parse_errors() {
        let r = call(r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"mouse_click"}}"#);
        assert_eq!(r["error"]["code"], -32602);
        let r = call("not json");
        assert_eq!(r["error"]["code"], -32700);
    }

    #[test]
    fn args_are_checked() {
        assert_eq!(check_args("screenshot", &json!({})), Ok(CheckedCall::Screenshot(None, 0)));
        assert_eq!(check_args("screenshot", &json!({"display": 2})), Ok(CheckedCall::Screenshot(None, 2)));
        assert_eq!(
            check_args("screenshot", &json!({"peer_id": "232134514", "display": 1})),
            Ok(CheckedCall::Screenshot(Some("232134514".into()), 1))
        );
        assert!(check_args("screenshot", &json!({"peer_id": "../x"})).is_err());
        assert!(check_args("send_chat", &json!({"peer_id": 5, "text": "hi"})).is_err());
        assert!(check_args("screenshot", &json!({"display": -1})).is_err());
        assert!(check_args("screenshot", &json!({"display": "0"})).is_err());
        assert!(check_args("send_chat", &json!({"text": "  "})).is_err());
        assert!(check_args("send_chat", &json!({"text": "x".repeat(501)})).is_err());
        assert_eq!(check_args("send_chat", &json!({"text": " hi "})), Ok(CheckedCall::Chat(None, "hi".into())));
        assert!(check_args("session_status", &json!([])).is_err());
    }

    #[test]
    fn several_sessions_at_once() {
        let on = vec![("s1".to_owned(), "111111111".to_owned()), ("s2".to_owned(), "222222222".to_owned())];
        assert_eq!(pick_session(&on, Some("222222222")), Ok("s2".to_owned()));
        assert_eq!(pick_session(&on, Some("111111111")), Ok("s1".to_owned()));
        assert!(pick_session(&on, None).unwrap_err().contains("Give peer_id"));
        assert!(pick_session(&on, Some("333333333")).unwrap_err().contains("not on for 333333333"));
        assert_eq!(pick_session(&on[..1], None), Ok("s1".to_owned()));
        assert_eq!(pick_session(&[], None), Err(ERR_NONE_ENABLED.to_owned()));
    }

    #[test]
    fn foreign_screenshot_sids_are_left_alone() {
        assert!(!take_screenshot_response("123e4567-e89b-12d3-a456-426614174000", b"x", ""));
        assert!(take_screenshot_response("mcp-999", b"x", ""));
    }
}
