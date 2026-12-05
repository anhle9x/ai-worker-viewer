//! AI Worker Viewer: which side of a remote session this copy may be.
//!
//! The AI Worker installers place `ai-worker-viewer.json` where only an
//! administrator of the computer can write (see `role_file`):
//!
//! ```json
//! {"role": "admin", "server": "host.example.com", "key": "<hbbs public key>"}
//! ```
//!
//! * `staff` (also when the file is missing or unreadable): the computer can only
//!   be controlled. Every outgoing connection is refused in the core, switching
//!   sides included, each incoming one must be accepted with a click, and the
//!   MCP bridge does not start.
//! * `admin`: the computer can only control others; the MCP bridge is on.
//!
//! On both sides hardware video coding stays on and the codec stays on Auto
//! (GPU first: H.265, then H.264, else AV1/VP9 on the CPU).
//!
//! AI Worker Viewer: bản này được làm phía nào của phiên điều khiển.
//! Bộ cài AI Worker đặt `ai-worker-viewer.json` ở chỗ chỉ quản trị máy mới ghi
//! được (xem `role_file`). Thiếu file hay file hỏng thì là `staff`: chỉ bị
//! điều khiển, mọi kết nối ra bị chặn trong lõi, kết nối vào phải bấm chấp nhận,
//! không có MCP. `admin`: chỉ điều khiển máy khác, có MCP.

use hbb_common::{config, log};
use std::path::PathBuf;
use std::sync::OnceLock;

pub const ROLE_FILE: &str = "ai-worker-viewer.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Staff,
    Admin,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct RoleConfig {
    pub role: Option<Role>,
    pub server: Option<String>,
    pub key: Option<String>,
}

static ROLE: OnceLock<Role> = OnceLock::new();

/// The role of this copy. Read once; staff unless the file says admin.
pub fn role() -> Role {
    *ROLE.get_or_init(|| load().role.unwrap_or(Role::Staff))
}

pub fn is_staff() -> bool {
    role() == Role::Staff
}

pub fn is_admin() -> bool {
    role() == Role::Admin
}

/// Where the role file lives: a place only an administrator of the computer can write.
/// Windows: next to the installed program (`C:\Program Files\AIWorkerViewer`).
/// macOS and Linux: a fixed system folder, so the signed app bundle stays untouched
/// and a copy of the app in the user's own folder cannot be given another role.
fn role_file() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
        return Some(dir.join(ROLE_FILE));
    }
    #[cfg(target_os = "macos")]
    return Some(PathBuf::from("/Library/Application Support/AIWorkerViewer").join(ROLE_FILE));
    #[cfg(not(any(windows, target_os = "macos")))]
    return Some(PathBuf::from("/etc/ai-worker-viewer").join(ROLE_FILE));
}

fn load() -> RoleConfig {
    let Some(path) = role_file() else {
        return RoleConfig::default();
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => parse(&text),
        Err(_) => RoleConfig::default(),
    }
}

/// Parse the role file. Anything not exactly right is dropped, never guessed:
/// an unknown role reads as no role (staff).
pub fn parse(text: &str) -> RoleConfig {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        log::error!("{ROLE_FILE}: not valid JSON, running as staff");
        return RoleConfig::default();
    };
    let role = match v.get("role").and_then(|x| x.as_str()) {
        Some("admin") => Some(Role::Admin),
        Some("staff") => Some(Role::Staff),
        _ => None,
    };
    let server = v
        .get("server")
        .and_then(|x| x.as_str())
        .filter(|s| is_host(s))
        .map(str::to_owned);
    let key = v
        .get("key")
        .and_then(|x| x.as_str())
        .filter(|s| is_key(s))
        .map(str::to_owned);
    RoleConfig { role, server, key }
}

/// A host name or address, with an optional port: letters, digits, `.-:[]`.
fn is_host(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 253
        && s
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c))
}

/// The hbbs public key: 44 characters of standard base64.
fn is_key(s: &str) -> bool {
    s.len() == 44
        && s
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+/=".contains(c))
}

/// Put the role into the settings the rest of the program already obeys.
/// Called from `load_custom_client`, before any settings are read.
pub fn apply() {
    let cfg = load();
    let role = *ROLE.get_or_init(|| cfg.role.unwrap_or(Role::Staff));
    {
        let mut hard = config::HARD_SETTINGS.write().unwrap();
        hard.insert(
            "conn-type".to_owned(),
            match role {
                Role::Staff => "incoming",
                Role::Admin => "outgoing",
            }
            .to_owned(),
        );
    }
    {
        let mut over = config::OVERWRITE_SETTINGS.write().unwrap();
        if let Some(server) = &cfg.server {
            over.insert("custom-rendezvous-server".to_owned(), server.clone());
        }
        if let Some(key) = &cfg.key {
            over.insert("key".to_owned(), key.clone());
        }
        over.insert("enable-hwcodec".to_owned(), "Y".to_owned());
        if role == Role::Staff {
            // accept each session with a click; no permanent or one-time password
            over.insert("approve-mode".to_owned(), "click".to_owned());
        }
    }
    {
        let mut builtin = config::BUILTIN_SETTINGS.write().unwrap();
        // no tray icon of its own: AI Worker is the one program people see
        builtin.insert("hide-tray".to_owned(), "Y".to_owned());
        // AI Worker runs only the ID and relay servers, no web API: without this the program
        // derives http://<server>:21114 and calls it for heartbeat, system info and audit, and
        // every call times out. With "N" the API address is empty and those calls are skipped.
        // AI Worker chỉ chạy máy chủ ID và chuyển tiếp, không có API web: không có dòng này thì
        // chương trình tự suy ra http://<máy chủ>:21114 rồi gọi heartbeat, thông tin máy, audit,
        // lần nào cũng hết giờ. Đặt "N" thì địa chỉ API rỗng và các lần gọi đó bị bỏ qua.
        builtin.insert(
            config::keys::OPTION_REGISTER_DEVICE.to_owned(),
            "N".to_owned(),
        );
    }
    config::OVERWRITE_DISPLAY_SETTINGS.write().unwrap().insert(
        config::keys::OPTION_CODEC_PREFERENCE.to_owned(),
        "auto".to_owned(),
    );
    log::info!("AI Worker Viewer role: {role:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789+/abcdA=";

    #[test]
    fn admin_with_server_and_key() {
        assert_eq!(KEY.len(), 44);
        let c = parse(&format!(
            r#"{{"role":"admin","server":"rd.example.com","key":"{KEY}"}}"#
        ));
        assert_eq!(c.role, Some(Role::Admin));
        assert_eq!(c.server.as_deref(), Some("rd.example.com"));
        assert_eq!(c.key.as_deref(), Some(KEY));
    }

    #[test]
    fn unknown_or_broken_means_no_role() {
        assert_eq!(parse(r#"{"role":"Admin"}"#).role, None);
        assert_eq!(parse(r#"{"role":"root"}"#).role, None);
        assert_eq!(parse("not json").role, None);
        assert_eq!(parse("").role, None);
    }

    #[test]
    fn bad_server_and_key_are_dropped() {
        let c = parse(r#"{"role":"staff","server":"a b; rm -rf /","key":"short"}"#);
        assert_eq!(c.role, Some(Role::Staff));
        assert_eq!(c.server, None);
        assert_eq!(c.key, None);
    }
}
