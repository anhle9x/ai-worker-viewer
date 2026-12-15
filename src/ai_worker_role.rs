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

/// The open window of a staff computer: written only by the AI Worker Tunnel service (SYSTEM/root) when the
/// person signed in lets admins in without a click for a while. `{"until": <unix seconds>, "password": "<random>"}`.
/// Cửa mở của máy nhân viên: chỉ dịch vụ AI Worker Tunnel (SYSTEM/root) ghi, khi người đăng nhập cho quản trị
/// vào không cần bấm trong một thời gian. `{"until": <giây unix>, "password": "<ngẫu nhiên>"}`.
pub const OPEN_FILE: &str = "viewer-open.json";

/// No window lasts longer than this from now, whatever the file says: a file written with a far `until`
/// (a broken clock, a hand edit) opens nothing.
/// Không cửa nào kéo dài quá mức này tính từ bây giờ, file ghi gì cũng vậy: file có `until` quá xa
/// (đồng hồ hỏng, sửa tay) không mở gì.
pub const OPEN_MAX_SECONDS: i64 = 24 * 3600;
/// Why a session let in by the open window ended when the window was turned off or closed. It holds "not allowed", so the admin's
/// Viewer does not connect again on its own (client::check_if_retry), which would only ask the person to accept.
/// Lý do phiên vào bằng cửa mở kết thúc khi cửa bị tắt hay bị đóng. Câu có "not allowed", để Viewer của quản trị không tự kết nối lại
/// (client::check_if_retry), việc đó chỉ khiến người dùng bị hỏi chấp nhận.
pub const OPEN_WINDOW_ENDED: &str = "Not allowed: this computer no longer lets admins in without asking";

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

/// Read an open-window file: its end and password, when the password is 16 to 64 letters and digits; anything else is refused,
/// never guessed.
/// Đọc file cửa mở: giờ hết hạn và mật khẩu, khi mật khẩu dài 16 tới 64 chữ cái và chữ số; sai khác là bỏ, không bao giờ đoán.
pub fn parse_open_file(text: &str) -> Option<(i64, String)> {
    let v = serde_json::from_str::<serde_json::Value>(text).ok()?;
    let until = v.get("until")?.as_i64()?;
    let password = v.get("password")?.as_str()?;
    if !(16..=64).contains(&password.len()) || !password.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    Some((until, password.to_owned()))
}

/// The password that lets someone in now: while `now < until <= now + OPEN_MAX_SECONDS`, else nothing.
/// Mật khẩu cho người mới vào lúc này: khi `now < until <= now + OPEN_MAX_SECONDS`, còn lại không có gì.
pub fn parse_open(text: &str, now: i64) -> Option<String> {
    let (until, password) = parse_open_file(text)?;
    if until <= now || until > now + OPEN_MAX_SECONDS {
        return None;
    }
    Some(password)
}

/// The open-window file of a staff computer, read again at each call; nothing on an admin computer or when there is no file.
/// On macOS and Linux it must be a plain file owned by root (the Tunnel service), so a file the person made cannot open anything.
/// File cửa mở của máy nhân viên, đọc lại mỗi lần gọi; không có gì trên máy quản trị hay khi không có file.
/// Trên macOS và Linux file phải là file thường của root (dịch vụ Tunnel), nên file do người dùng tự tạo không mở được gì.
fn read_open_file() -> Option<String> {
    if !is_staff() {
        return None;
    }
    let path = role_file()?.parent()?.join(OPEN_FILE);
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.file_type().is_file() || meta.len() > 4096 {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.uid() != 0 {
            log::error!("{OPEN_FILE}: not owned by root, ignored");
            return None;
        }
    }
    std::fs::read_to_string(&path).ok()
}

/// The password a new login may use now. Checked against the clock at each login, so a sleeping computer, a closed tray or a
/// stopped Tunnel cannot let anyone in after the window's end.
/// Mật khẩu mà lần đăng nhập mới được dùng lúc này. So với đồng hồ mỗi lần đăng nhập, nên máy ngủ, khay bị tắt hay Tunnel dừng
/// không cho được ai vào sau giờ hết hạn của cửa.
pub fn open_window() -> Option<String> {
    let text = read_open_file()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    parse_open(&text, now)
}

/// The password a session let in by the window keeps it alive with. When the time is up the Tunnel leaves the file with the
/// same password, so a session already in goes on (the user's choice); when the person turns it off or an admin closes it, the
/// Tunnel removes the file, and the session ends within a second.
/// Mật khẩu giữ cho phiên đã vào bằng cửa tiếp tục chạy. Khi hết giờ Tunnel để lại file với cùng mật khẩu, nên phiên đã vào vẫn
/// chạy tiếp (người dùng chọn vậy); khi người dùng tắt hay quản trị đóng, Tunnel xoá file, và phiên kết thúc trong vòng một giây.
pub fn session_password() -> Option<String> {
    parse_open_file(&read_open_file()?).map(|(_, p)| p)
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

    const PW: &str = "Abcdefgh12345678XyZ9";

    #[test]
    fn open_window_only_inside_its_time() {
        let now = 1_000_000;
        let file = |until: i64, pw: &str| format!(r#"{{"until":{until},"password":"{pw}"}}"#);
        assert_eq!(parse_open(&file(now + 3600, PW), now).as_deref(), Some(PW));
        // over, or exactly at its end
        assert_eq!(parse_open(&file(now - 1, PW), now), None);
        assert_eq!(parse_open(&file(now, PW), now), None);
        // too far ahead: a wrong clock or a hand edit opens nothing
        assert_eq!(parse_open(&file(now + OPEN_MAX_SECONDS + 1, PW), now), None);
        assert_eq!(parse_open(&file(now + OPEN_MAX_SECONDS, PW), now).as_deref(), Some(PW));
    }

    #[test]
    fn open_window_refuses_bad_passwords_and_files() {
        let now = 1_000_000;
        let until = now + 60;
        for pw in ["", "short", "has space in it 123", "Ünïcödé1234567890", &"a".repeat(65)] {
            assert_eq!(parse_open(&format!(r#"{{"until":{until},"password":"{pw}"}}"#), now), None, "{pw}");
        }
        assert_eq!(parse_open(r#"{"until":"9999999999","password":"Abcdefgh12345678"}"#, now), None);
        assert_eq!(parse_open(r#"{"password":"Abcdefgh12345678"}"#, now), None);
        assert_eq!(parse_open("not json", now), None);
    }

    #[test]
    fn a_session_outlives_the_end_but_not_the_file() {
        // past its end nobody new comes in, but the password is still read for a session already in
        let text = format!(r#"{{"until":5,"password":"{PW}"}}"#);
        assert_eq!(parse_open(&text, 1_000_000), None);
        assert_eq!(parse_open_file(&text).map(|(_, p)| p).as_deref(), Some(PW));
        assert_eq!(parse_open_file(r#"{"until":5,"password":"short"}"#), None);
    }

    #[test]
    fn bad_server_and_key_are_dropped() {
        let c = parse(r#"{"role":"staff","server":"a b; rm -rf /","key":"short"}"#);
        assert_eq!(c.role, Some(Role::Staff));
        assert_eq!(c.server, None);
        assert_eq!(c.key, None);
    }
}
