//! Phần chung giữa bộ theo dõi (luồng nền, main.rs) và giao diện (ui.rs).
//! Bộ theo dõi ghi trạng thái vào SNAP và LOG; giao diện chỉ đọc chúng.
//! Giao diện đổi cài đặt bằng set_toggles(); bộ theo dõi thấy TOGGLES_GEN tăng thì áp dụng lại.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

/// Báo mọi luồng dừng (Thoát trên khay, đăng xuất, tắt máy, Ctrl+C).
pub static STOP: AtomicBool = AtomicBool::new(false);
/// Bộ theo dõi đã trả mọi app về bình thường và thoát vòng lặp.
pub static DONE: AtomicBool = AtomicBool::new(false);
/// Tạm dừng: bộ theo dõi trả app về bình thường và không chỉnh gì cho tới khi bỏ tạm dừng.
pub static PAUSED: AtomicBool = AtomicBool::new(false);
/// Có cửa sổ console (chạy bằng tham số dòng lệnh) thì log() in ra console.
pub static CONSOLE: AtomicBool = AtomicBool::new(false);
/// Tăng mỗi lần cài đặt đổi.
pub static TOGGLES_GEN: AtomicU64 = AtomicU64::new(0);

/// Một dòng trong bảng theo dõi.
#[derive(Clone, Debug, Default)]
pub struct AppRow {
    /// Tên exe, viết thường (vd. "zalo.exe").
    pub name: String,
    /// "Chat", "AI", "Launcher", "AI (đề xuất)".
    pub kind: String,
    /// Tiếng Việt ngắn: "Đang dùng", "Chạy nền - đã giảm", "Đang gọi voice", "Thu xuống khay - đã giảm", ...
    pub status: String,
    /// Working set tổng của mọi tiến trình của app (MB), đo ở lượt gần nhất.
    pub ram_mb: u64,
    pub procs: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub ram_load: u32,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub rows: Vec<AppRow>,
    /// Tên exe game đang chạy, nếu có.
    pub gaming: Option<String>,
    /// Tổng RAM đã giải phóng nhờ trim kể từ lúc mở (MB, cộng before-after mỗi lần trim).
    pub freed_mb: u64,
    /// Số lần trim kể từ lúc mở.
    pub trims: u64,
    /// "Tắt", "Chưa cài Antigravity CLI (agy)", "Đang hỏi AI...", "Lần cuối 10:32: giữ nguyên", ...
    pub ai_status: String,
    /// Đã chạy được mấy giây.
    pub uptime_secs: u64,
}

pub static SNAP: Mutex<Option<Snapshot>> = Mutex::new(None);

pub fn set_snapshot(s: Snapshot) {
    *SNAP.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
}

pub fn snapshot() -> Snapshot {
    SNAP.lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

const LOG_MAX: usize = 300;
static LOG: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
/// Tăng mỗi lần có dòng log mới (giao diện chỉ vẽ lại khi số này đổi).
pub static LOG_GEN: AtomicU64 = AtomicU64::new(0);

/// Ghi một dòng log (đã có sẵn giờ ở đầu nếu cần). In ra console nếu đang có console.
pub fn log(line: impl Into<String>) {
    let line = line.into();
    if CONSOLE.load(Ordering::Relaxed) {
        println!("{line}");
    }
    let mut q = LOG.lock().unwrap_or_else(|e| e.into_inner());
    for l in line.lines() {
        if l.trim().is_empty() {
            continue;
        }
        if q.len() >= LOG_MAX {
            q.pop_front();
        }
        q.push_back(l.to_string());
    }
    LOG_GEN.fetch_add(1, Ordering::SeqCst);
}

/// Bản sao các dòng log, cũ nhất trước.
pub fn log_lines() -> Vec<String> {
    LOG.lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .cloned()
        .collect()
}

/// Cài đặt bật/tắt được trên giao diện. Lưu ở %APPDATA%\RamGuard\settings.json.
#[derive(Clone, Debug, PartialEq)]
pub struct Toggles {
    /// Trim RAM app nền.
    pub trim: bool,
    /// Efficiency mode (EcoQoS) cho app nền.
    pub eco: bool,
    /// Giữ bình thường app đang gọi voice / phát âm thanh.
    pub audio: bool,
    /// Chế độ chơi game (LoL, FC Online).
    pub game_mode: bool,
    /// Giảm RAM AI app (Claude, Gemini, Antigravity) khi bấm X thu xuống khay.
    pub tray: bool,
    /// AI tự quản lý qua Antigravity CLI.
    pub ai: bool,
    /// Giới hạn RAM mỗi app nền (MB), 0 = tắt.
    pub cap_mb: u64,
    /// Trim theo nhịp khi RAM máy >= N%, 0 = luôn.
    pub trim_above: u32,
    /// Khởi động cùng Windows (HKCU\...\Run).
    pub autostart: bool,
}

impl Default for Toggles {
    fn default() -> Self {
        Toggles {
            trim: true,
            eco: true,
            audio: true,
            game_mode: true,
            tray: true,
            ai: true,
            cap_mb: 300,
            trim_above: 80,
            autostart: false,
        }
    }
}

static TOGGLES: Mutex<Option<Toggles>> = Mutex::new(None);

pub fn toggles() -> Toggles {
    TOGGLES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

/// Đổi cài đặt: lưu file và báo bộ theo dõi. Không làm gì nếu giống hệt.
pub fn set_toggles(t: Toggles) {
    {
        let mut g = TOGGLES.lock().unwrap_or_else(|e| e.into_inner());
        if g.as_ref() == Some(&t) {
            return;
        }
        *g = Some(t.clone());
    }
    save_settings(&t);
    TOGGLES_GEN.fetch_add(1, Ordering::SeqCst);
}

fn settings_path() -> Option<std::path::PathBuf> {
    let dir = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("RamGuard");
    Some(dir.join("settings.json"))
}

/// Đọc cài đặt đã lưu (thiếu hay hỏng thì dùng mặc định) và đặt làm cài đặt hiện tại.
pub fn load_settings() -> Toggles {
    let d = Toggles::default();
    let t = settings_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .map(|v| {
            let b = |k: &str, def: bool| v[k].as_bool().unwrap_or(def);
            Toggles {
                trim: b("trim", d.trim),
                eco: b("eco", d.eco),
                audio: b("audio", d.audio),
                game_mode: b("game_mode", d.game_mode),
                tray: b("tray", d.tray),
                ai: b("ai", d.ai),
                cap_mb: v["cap_mb"].as_u64().map_or(d.cap_mb, |n| n.min(100_000)),
                trim_above: v["trim_above"]
                    .as_u64()
                    .map_or(d.trim_above, |n| n.min(100) as u32),
                autostart: b("autostart", d.autostart),
            }
        })
        .unwrap_or(d);
    *TOGGLES.lock().unwrap_or_else(|e| e.into_inner()) = Some(t.clone());
    t
}

fn save_settings(t: &Toggles) {
    let Some(p) = settings_path() else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let v = serde_json::json!({
        "trim": t.trim, "eco": t.eco, "audio": t.audio, "game_mode": t.game_mode,
        "tray": t.tray, "ai": t.ai, "cap_mb": t.cap_mb, "trim_above": t.trim_above,
        "autostart": t.autostart,
    });
    let tmp = p.with_extension("json.tmp");
    if std::fs::write(&tmp, v.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, &p);
    }
}
