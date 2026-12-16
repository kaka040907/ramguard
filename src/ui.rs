//! Giao diện Windows (khay hệ thống + bảng theo dõi) cho RamGuard.
//! Chạy hoàn toàn trên luồng chính bằng Win32 thuần (windows-sys 0.59), nhẹ RAM, không tạo luồng phụ.

use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use windows_sys::core::{PCWSTR, PWSTR};
use windows_sys::Win32::Foundation::{
    ERROR_SUCCESS, HMODULE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
    GetSysColorBrush, InvalidateRect, SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, COLOR_BTNFACE, DEFAULT_CHARSET, DEFAULT_PITCH, DT_END_ELLIPSIS, DT_LEFT,
    DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FF_DONTCARE, FW_BOLD, FW_NORMAL, HBRUSH, HFONT,
    HGDIOBJ, OUT_DEFAULT_PRECIS, PAINTSTRUCT, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, BST_CHECKED, BST_UNCHECKED, EM_SCROLLCARET, EM_SETLIMITTEXT, EM_SETSEL,
    ICC_LISTVIEW_CLASSES, ICC_PROGRESS_CLASS, ICC_STANDARD_CLASSES, ICC_UPDOWN_CLASS,
    INITCOMMONCONTROLSEX, LVCFMT_LEFT, LVCFMT_RIGHT, LVCF_FMT, LVCF_SUBITEM, LVCF_TEXT,
    LVCF_WIDTH, LVCOLUMNW, LVIF_TEXT, LVITEMW, LVM_DELETEITEM, LVM_INSERTCOLUMNW, LVM_INSERTITEMW,
    LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETITEMTEXTW, LVS_EX_DOUBLEBUFFER, LVS_EX_FULLROWSELECT,
    LVS_NOSORTHEADER, LVS_REPORT, LVS_SINGLESEL, NMHDR, NMUPDOWN, PBM_SETPOS, PBM_SETRANGE32,
    PROGRESS_CLASSW, UDM_SETBUDDY, UDM_SETPOS32, UDM_SETRANGE32, UDN_DELTAPOS, UDS_ALIGNRIGHT,
    UDS_ARROWKEYS, UDS_NOTHOUSANDS, UDS_SETBUDDYINT, UPDOWN_CLASSW, WC_LISTVIEWW,
};
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, DrawIconEx, FindWindowW, GetClientRect, GetCursorPos,
    GetMessageW, GetWindowTextLengthW, GetWindowTextW, IsDialogMessageW, IsIconic, KillTimer,
    LoadCursorW, LoadIconW, LoadImageW, PostMessageW, PostQuitMessage, RegisterClassExW,
    RegisterWindowMessageW, SendMessageW, SetForegroundWindow, SetTimer, SetWindowPos,
    SetWindowTextW, ShowWindow, SystemParametersInfoW, TrackPopupMenu, TranslateMessage,
    BM_GETCHECK, BM_SETCHECK, BN_CLICKED, BS_AUTOCHECKBOX, BS_GROUPBOX, BS_PUSHBUTTON, CS_HREDRAW,
    CS_VREDRAW, DI_NORMAL, EN_KILLFOCUS, ES_AUTOVSCROLL, ES_MULTILINE, ES_NUMBER, ES_READONLY,
    HICON, HMENU, ICON_BIG, ICON_SMALL, IDCANCEL, IDC_ARROW, IDI_APPLICATION, IMAGE_ICON,
    LR_DEFAULTCOLOR, MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, SPI_GETWORKAREA,
    SWP_NOZORDER, SW_RESTORE, SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, WM_APP,
    WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_CREATE, WM_DESTROY, WM_ENDSESSION, WM_LBUTTONDBLCLK,
    WM_LBUTTONUP, WM_NOTIFY, WM_NULL, WM_PAINT, WM_QUERYENDSESSION, WM_RBUTTONUP, WM_SETFONT,
    WM_SETICON, WM_TIMER, WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_CLIENTEDGE,
    WS_GROUP, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

use crate::shared::{self, Snapshot, Toggles};

// Tên lớp cửa sổ cố định (dùng lại cho signal_existing).
const TRAY_CLASS: &str = "RamGuardTrayWnd";
const DASH_CLASS: &str = "RamGuardDashboard";

// Thông điệp riêng của ứng dụng.
const WM_TRAY: u32 = WM_APP + 1;
const WM_SHOW_DASH: u32 = WM_APP + 2;

// ID biểu tượng khay và tài nguyên icon trong file .exe.
const TRAY_ICON_ID: u32 = 1;
const RES_ICON_ID: usize = 1;

// ID bộ định thời và chu kỳ làm mới (ms).
const TIMER_TRAY: usize = 1;
const TIMER_DASH: usize = 2;
const REFRESH_MS: u32 = 1500;

// ID mục trình đơn chuột phải trên khay.
const ID_MENU_OPEN: usize = 1001;
const ID_MENU_PAUSE: usize = 1002;
const ID_MENU_EXIT: usize = 1003;

// ID các control trên bảng theo dõi.
const ID_CHK_TRIM: u16 = 2001;
const ID_CHK_ECO: u16 = 2002;
const ID_CHK_AUDIO: u16 = 2003;
const ID_CHK_GAME_MODE: u16 = 2004;
const ID_CHK_TRAY: u16 = 2005;
const ID_CHK_AI: u16 = 2006;
const ID_CHK_AUTOSTART: u16 = 2007;
const ID_EDT_CAP: u16 = 2010;
const ID_UD_CAP: u16 = 2011;
const ID_EDT_TRIM_ABOVE: u16 = 2012;
const ID_UD_TRIM_ABOVE: u16 = 2013;
const ID_BTN_PAUSE: u16 = 2020;

// Cờ Static bổ sung (tránh thêm feature Win32_System_SystemServices).
const SS_NOPREFIX: u32 = 0x0080;
const SS_ENDELLIPSIS: u32 = 0x4000;

// Kích thước logic (tại 96 DPI) của bảng theo dõi.
const DASH_LOGICAL_W: i32 = 780;
const DASH_LOGICAL_H: i32 = 660;
const HEADER_LOGICAL_H: i32 = 68;

// Màu nhấn dải tiêu đề: xanh ngọc #0F766E (Win32 COLORREF là 0x00BBGGRR).
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}
const HEADER_BG_COLOR: u32 = rgb(0x0F, 0x76, 0x6E);
const HEADER_TITLE_COLOR: u32 = rgb(0xFF, 0xFF, 0xFF);
const HEADER_SUB_COLOR: u32 = rgb(0xE2, 0xF5, 0xF3);

// Đường dẫn Registry cho mục khởi động cùng Windows.
const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE_NAME: &str = "RamGuard";

/// Trạng thái bảng theo dõi (chỉ tồn tại khi cửa sổ đang mở, đóng là giải phóng toàn bộ).
struct DashState {
    hwnd: HWND,
    dpi: u32,
    font_ui: HFONT,
    font_title: HFONT,
    header_brush: HBRUSH,
    icon_header: HICON,
    icon_header_owned: bool,
    icon_big: HICON,
    icon_big_owned: bool,
    icon_small: HICON,
    icon_small_owned: bool,

    // Thống kê & bảng tiến trình
    pb_ram: HWND,
    lbl_ram: HWND,
    lbl_freed: HWND,
    lbl_uptime: HWND,
    lv_apps: HWND,

    // Cài đặt
    chk_trim: HWND,
    chk_eco: HWND,
    chk_audio: HWND,
    chk_game_mode: HWND,
    chk_tray: HWND,
    chk_ai: HWND,
    chk_autostart: HWND,

    edt_cap: HWND,
    ud_cap: HWND,
    edt_trim_above: HWND,
    ud_trim_above: HWND,
    btn_pause: HWND,

    // Trạng thái AI & nhật ký
    lbl_ai: HWND,
    edt_log: HWND,

    // Bộ đệm để chỉ cập nhật khi dữ liệu đổi
    cached_rows: Vec<[String; 5]>,
    last_log_gen: u64,
    last_header_status: String,
    last_paused: bool,
    initializing: bool,
}

/// Trạng thái toàn cục của giao diện trên luồng chính.
struct UiState {
    hinst: HMODULE,
    tray_hwnd: HWND,
    tray_icon: HICON,
    tray_icon_owned: bool,
    tray_added: bool,
    taskbar_created_msg: u32,
    balloon_shown: bool,
    quitting: bool,
    dash: Option<DashState>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            hinst: ptr::null_mut(),
            tray_hwnd: ptr::null_mut(),
            tray_icon: ptr::null_mut(),
            tray_icon_owned: false,
            tray_added: false,
            taskbar_created_msg: 0,
            balloon_shown: false,
            quitting: false,
            dash: None,
        }
    }
}

thread_local! {
    static UI: RefCell<UiState> = RefCell::new(UiState::default());
}

// ============================================================================
// API CÔNG KHAI
// ============================================================================

/// Tìm bản RamGuard đang chạy và gửi thông điệp yêu cầu mở bảng theo dõi.
/// Trả về `true` nếu tìm thấy bản đang chạy.
pub fn signal_existing() -> bool {
    let class_w = to_wide(TRAY_CLASS);
    unsafe {
        let hwnd = FindWindowW(class_w.as_ptr(), ptr::null());
        if !hwnd.is_null() {
            PostMessageW(hwnd, WM_SHOW_DASH, 0, 0);
            return true;
        }
    }
    false
}

/// Khởi chạy vòng lặp giao diện trên luồng chính.
/// Trả về khi người dùng chọn Thoát, phiên Windows kết thúc, hoặc luồng nền đã dừng.
pub fn run_gui(start_hidden: bool) {
    unsafe {
        // Khởi tạo Common Controls v6 cho ListView, ProgressBar, UpDown, Button/Edit.
        let icc = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_LISTVIEW_CLASSES
                | ICC_PROGRESS_CLASS
                | ICC_UPDOWN_CLASS
                | ICC_STANDARD_CLASSES,
        };
        InitCommonControlsEx(&icc);

        let hinst = GetModuleHandleW(ptr::null());

        // Tự sửa đường dẫn khởi động cùng Windows (phòng khi file exe bị dời chỗ).
        // Chỉ ghi lại khi người dùng đang bật; không bao giờ xóa ở đây — chỉ xóa khi bỏ chọn ô.
        if shared::toggles().autostart {
            apply_autostart(true);
        }

        let taskbar_msg = RegisterWindowMessageW(to_wide("TaskbarCreated").as_ptr());

        // Tải biểu tượng khay (16 px theo DPI hệ thống, dự phòng IDI_APPLICATION).
        let sys_dpi = get_system_dpi();
        let tray_px = scale_dpi(16, sys_dpi);
        let (tray_icon, tray_icon_owned) = load_app_icon(hinst, tray_px);

        // Đăng ký lớp cửa sổ ẩn cho khay và lớp bảng theo dõi.
        register_tray_class(hinst);
        register_dash_class(hinst);

        UI.with(|u| {
            let mut s = u.borrow_mut();
            s.hinst = hinst;
            s.tray_icon = tray_icon;
            s.tray_icon_owned = tray_icon_owned;
            s.taskbar_created_msg = taskbar_msg;
        });

        // Tạo cửa sổ ẩn sở hữu biểu tượng khay hệ thống.
        let tray_class_w = to_wide(TRAY_CLASS);
        let tray_title_w = to_wide("RamGuard");
        let tray_hwnd = CreateWindowExW(
            0,
            tray_class_w.as_ptr(),
            tray_title_w.as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            hinst,
            ptr::null(),
        );
        if tray_hwnd.is_null() {
            cleanup_tray_resources();
            return;
        }

        UI.with(|u| u.borrow_mut().tray_hwnd = tray_hwnd);

        // Thêm biểu tượng vào khay hệ thống.
        add_tray_icon(tray_hwnd);

        // Mở bảng theo dõi trừ khi khởi động ẩn (--autostart / --minimized).
        if !start_hidden {
            open_or_focus_dashboard();
        }

        // Vòng lặp thông điệp chính; dùng IsDialogMessageW để phím Tab và Escape hoạt động.
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            let dash_hwnd = UI.with(|u| {
                u.borrow()
                    .dash
                    .as_ref()
                    .map(|d| d.hwnd)
                    .unwrap_or(ptr::null_mut())
            });
            if !dash_hwnd.is_null() && IsDialogMessageW(dash_hwnd, &msg) != 0 {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        // Dọn dẹp cuối cùng khi thoát vòng lặp.
        remove_tray_icon();
        cleanup_tray_resources();
    }
}

// ============================================================================
// ĐĂNG KÝ LỚP CỬA SỔ & TIỆN ÍCH CHUNG
// ============================================================================

unsafe fn register_tray_class(hinst: HMODULE) {
    let class_w = to_wide(TRAY_CLASS);
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(tray_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: ptr::null_mut(),
        hCursor: ptr::null_mut(),
        hbrBackground: ptr::null_mut(),
        lpszMenuName: ptr::null(),
        lpszClassName: class_w.as_ptr(),
        hIconSm: ptr::null_mut(),
    };
    RegisterClassExW(&wc);
}

unsafe fn register_dash_class(hinst: HMODULE) {
    let class_w = to_wide(DASH_CLASS);
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(dash_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: ptr::null_mut(),
        hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
        hbrBackground: GetSysColorBrush(COLOR_BTNFACE),
        lpszMenuName: ptr::null(),
        lpszClassName: class_w.as_ptr(),
        hIconSm: ptr::null_mut(),
    };
    RegisterClassExW(&wc);
}

/// Chuyển chuỗi Rust UTF-8 sang UTF-16 kết thúc bằng ký tự NUL.
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Chép chuỗi UTF-8 vào bộ đệm UTF-16 cố định, luôn kết thúc bằng NUL.
fn copy_wide_into<const N: usize>(dst: &mut [u16; N], s: &str) {
    dst.fill(0);
    if N == 0 {
        return;
    }
    for (slot, code_unit) in dst.iter_mut().take(N - 1).zip(s.encode_utf16()) {
        *slot = code_unit;
    }
}

/// Tải biểu tượng tài nguyên ID 1 với kích thước mong muốn; nếu không có thì dùng IDI_APPLICATION.
/// Trả về `(hicon, owned)` để biết có cần gọi `DestroyIcon` khi hủy hay không.
unsafe fn load_app_icon(hinst: HMODULE, size: i32) -> (HICON, bool) {
    let h = LoadImageW(
        hinst,
        RES_ICON_ID as PCWSTR,
        IMAGE_ICON,
        size,
        size,
        LR_DEFAULTCOLOR,
    );
    if !h.is_null() {
        return (h as HICON, true);
    }
    let fallback = LoadIconW(ptr::null_mut(), IDI_APPLICATION);
    (fallback, false)
}

unsafe fn get_system_dpi() -> u32 {
    let d = GetDpiForSystem();
    if d == 0 { 96 } else { d }
}

unsafe fn get_window_dpi(hwnd: HWND) -> u32 {
    let d = GetDpiForWindow(hwnd);
    if d == 0 { get_system_dpi() } else { d }
}

/// Quy đổi kích thước logic (96 DPI) sang pixel vật lý theo DPI thực tế.
#[inline]
fn scale_dpi(logical: i32, dpi: u32) -> i32 {
    (logical * dpi as i32 + 48) / 96
}

/// Tạo phông Segoe UI theo cỡ chữ (pt) và độ đậm, đã quy đổi theo DPI.
unsafe fn create_segoe_font(pt: i32, dpi: u32, bold: bool) -> HFONT {
    let height = -((pt * dpi as i32 + 36) / 72);
    let weight = if bold { FW_BOLD } else { FW_NORMAL } as i32;
    let face = to_wide("Segoe UI");
    CreateFontW(
        height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        (DEFAULT_PITCH | FF_DONTCARE) as u32,
        face.as_ptr(),
    )
}

/// Định dạng dung lượng MB sang chuỗi gọn (MB hoặc GB).
fn format_ram_mb(mb: u64) -> String {
    if mb >= 1024 {
        format!("{:.1} GB", mb as f64 / 1024.0)
    } else {
        format!("{mb} MB")
    }
}

/// Định dạng thời gian chạy sang tiếng Việt dễ đọc.
fn format_uptime(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h} giờ {m:02} phút")
    } else if m > 0 {
        format!("{m} phút {s:02} giây")
    } else {
        format!("{s} giây")
    }
}

/// Tạo chuỗi chú thích (tooltip) cho biểu tượng khay (tối đa 127 ký tự).
fn build_tray_tooltip(snap: &Snapshot) -> String {
    format!(
        "RamGuard - RAM {}% - đã giải phóng {}",
        snap.ram_load,
        format_ram_mb(snap.freed_mb)
    )
}

/// Tạo chuỗi trạng thái hiển thị ở dải tiêu đề bảng theo dõi.
fn build_header_status(snap: &Snapshot, paused: bool) -> String {
    let mut s = if paused {
        String::from("Đang tạm dừng")
    } else {
        String::from("Đang bảo vệ máy")
    };
    if let Some(ref game) = snap.gaming {
        if !game.is_empty() {
            s.push_str(" • Đang chơi: ");
            s.push_str(game);
        }
    }
    s
}

/// Đọc chuỗi hiện tại của một control (Edit/Static).
unsafe fn get_window_text_string(hwnd: HWND) -> String {
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len as usize) + 1];
    let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if copied <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..copied as usize])
}

/// Đặt chuỗi cho một control.
unsafe fn set_window_text_str(hwnd: HWND, text: &str) {
    let w = to_wide(text);
    SetWindowTextW(hwnd, w.as_ptr());
}

// ============================================================================
// KHỞI ĐỘNG CÙNG WINDOWS (REGISTRY HKCU\...\Run)
// ============================================================================

/// Ghi hoặc xóa đúng một giá trị "RamGuard" trong HKCU\Software\Microsoft\Windows\CurrentVersion\Run.
fn apply_autostart(enable: bool) {
    let subkey_w = to_wide(RUN_SUBKEY);
    let val_name_w = to_wide(RUN_VALUE_NAME);

    unsafe {
        if enable {
            let Ok(exe_path) = std::env::current_exe() else {
                return;
            };
            let cmd = format!("\"{}\" --autostart", exe_path.display());
            let cmd_w = to_wide(&cmd);

            let mut hkey: HKEY = ptr::null_mut();
            let status = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey_w.as_ptr(),
                0,
                ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                ptr::null(),
                &mut hkey,
                ptr::null_mut(),
            );
            if status == ERROR_SUCCESS {
                let byte_len = (cmd_w.len() * size_of::<u16>()) as u32;
                RegSetValueExW(
                    hkey,
                    val_name_w.as_ptr(),
                    0,
                    REG_SZ,
                    cmd_w.as_ptr() as *const u8,
                    byte_len,
                );
                RegCloseKey(hkey);
            }
        } else {
            let mut hkey: HKEY = ptr::null_mut();
            let status = RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey_w.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            );
            if status == ERROR_SUCCESS {
                RegDeleteValueW(hkey, val_name_w.as_ptr());
                RegCloseKey(hkey);
            }
        }
    }
}

// ============================================================================
// KHAY HỆ THỐNG (TRAY ICON & POPUP MENU)
// ============================================================================

unsafe fn add_tray_icon(hwnd: HWND) {
    let icon = UI.with(|u| u.borrow().tray_icon);
    let snap = shared::snapshot();
    let tip = build_tray_tooltip(&snap);

    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = icon;
    copy_wide_into(&mut nid.szTip, &tip);

    if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
        UI.with(|u| u.borrow_mut().tray_added = true);
    }
}

unsafe fn update_tray_tooltip() {
    let (hwnd, added) = UI.with(|u| {
        let s = u.borrow();
        (s.tray_hwnd, s.tray_added)
    });
    if hwnd.is_null() || !added {
        return;
    }
    let snap = shared::snapshot();
    let tip = build_tray_tooltip(&snap);

    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    nid.uFlags = NIF_TIP;
    copy_wide_into(&mut nid.szTip, &tip);

    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

unsafe fn show_tray_balloon(title: &str, text: &str) {
    let (hwnd, added) = UI.with(|u| {
        let s = u.borrow();
        (s.tray_hwnd, s.tray_added)
    });
    if hwnd.is_null() || !added {
        return;
    }

    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = NIIF_INFO;
    copy_wide_into(&mut nid.szInfoTitle, title);
    copy_wide_into(&mut nid.szInfo, text);

    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

unsafe fn remove_tray_icon() {
    let (hwnd, added) = UI.with(|u| {
        let mut s = u.borrow_mut();
        let was = s.tray_added;
        s.tray_added = false;
        (s.tray_hwnd, was)
    });
    if hwnd.is_null() || !added {
        return;
    }

    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ICON_ID;
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn cleanup_tray_resources() {
    let (icon, owned) = UI.with(|u| {
        let mut s = u.borrow_mut();
        let res = (s.tray_icon, s.tray_icon_owned);
        s.tray_icon = ptr::null_mut();
        s.tray_icon_owned = false;
        res
    });
    if owned && !icon.is_null() {
        DestroyIcon(icon);
    }
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let hmenu = CreatePopupMenu();
    if hmenu.is_null() {
        return;
    }

    let paused = shared::PAUSED.load(Ordering::Acquire);
    let pause_flags = MF_STRING | if paused { MF_CHECKED } else { MF_UNCHECKED };

    AppendMenuW(
        hmenu,
        MF_STRING,
        ID_MENU_OPEN,
        to_wide("Mở bảng theo dõi").as_ptr(),
    );
    AppendMenuW(hmenu, pause_flags, ID_MENU_PAUSE, to_wide("Tạm dừng").as_ptr());
    AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
    AppendMenuW(
        hmenu,
        MF_STRING,
        ID_MENU_EXIT,
        to_wide("Thoát RamGuard (trả app về bình thường)").as_ptr(),
    );

    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);

    // Đưa cửa sổ chủ khay lên trước khi mở trình đơn để bấm ra ngoài là tự đóng.
    SetForegroundWindow(hwnd);
    TrackPopupMenu(
        hmenu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        hwnd,
        ptr::null(),
    );
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(hmenu);
}

/// Đợi luồng nền báo DONE tối đa `max_ms` mili-giây (kiểm tra mỗi 100 ms).
fn wait_for_backend_done(max_ms: u64) {
    let steps = max_ms / 100;
    for _ in 0..steps {
        if shared::DONE.load(Ordering::Acquire) {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// Dừng gọn ứng dụng khi người dùng chọn Thoát trên khay.
unsafe fn exit_gracefully(tray_hwnd: HWND) {
    let already = UI.with(|u| {
        let mut s = u.borrow_mut();
        let prev = s.quitting;
        s.quitting = true;
        prev
    });
    if already {
        return;
    }

    // Báo luồng nền dừng và chờ trả các app về bình thường (tối đa 8 giây).
    shared::STOP.store(true, Ordering::SeqCst);
    wait_for_backend_done(8_000);

    remove_tray_icon();

    // Đóng bảng theo dõi nếu đang mở.
    let dash_hwnd = UI.with(|u| {
        u.borrow()
            .dash
            .as_ref()
            .map(|d| d.hwnd)
            .unwrap_or(ptr::null_mut())
    });
    if !dash_hwnd.is_null() {
        DestroyWindow(dash_hwnd);
    }

    DestroyWindow(tray_hwnd);
    PostQuitMessage(0);
}

/// Hàm xử lý thông điệp cho cửa sổ ẩn sở hữu biểu tượng khay.
unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let taskbar_msg = UI.with(|u| u.borrow().taskbar_created_msg);
    if taskbar_msg != 0 && msg == taskbar_msg {
        // Explorer vừa khởi động lại -> biểu tượng cũ đã mất, thêm lại.
        let quitting = UI.with(|u| {
            let mut s = u.borrow_mut();
            s.tray_added = false;
            s.quitting
        });
        if !quitting {
            add_tray_icon(hwnd);
        }
        return 0;
    }

    match msg {
        WM_CREATE => {
            SetTimer(hwnd, TIMER_TRAY, REFRESH_MS, None);
            0
        }
        WM_TRAY => {
            let ev = (lparam as u32) & 0xFFFF;
            match ev {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => open_or_focus_dashboard(),
                WM_RBUTTONUP | WM_CONTEXTMENU => show_tray_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_SHOW_DASH => {
            open_or_focus_dashboard();
            0
        }
        WM_TIMER => {
            if wparam == TIMER_TRAY {
                // Nếu luồng nền đã dừng từ nơi khác (vd. Ctrl+C) thì tự dọn khay và thoát.
                if shared::STOP.load(Ordering::Acquire) && shared::DONE.load(Ordering::Acquire) {
                    UI.with(|u| u.borrow_mut().quitting = true);
                    remove_tray_icon();
                    let dash_hwnd = UI.with(|u| {
                        u.borrow()
                            .dash
                            .as_ref()
                            .map(|d| d.hwnd)
                            .unwrap_or(ptr::null_mut())
                    });
                    if !dash_hwnd.is_null() {
                        DestroyWindow(dash_hwnd);
                    }
                    DestroyWindow(hwnd);
                    PostQuitMessage(0);
                    return 0;
                }
                // NIM_ADD có thể thất bại lúc vừa đăng nhập (khay chưa sẵn sàng) -> thử lại mỗi nhịp.
                let (added, quitting) = UI.with(|u| {
                    let s = u.borrow();
                    (s.tray_added, s.quitting)
                });
                if !added && !quitting {
                    add_tray_icon(hwnd);
                }
                update_tray_tooltip();
            }
            0
        }
        WM_COMMAND => {
            let cmd = (wparam & 0xFFFF) as usize;
            match cmd {
                ID_MENU_OPEN => open_or_focus_dashboard(),
                ID_MENU_PAUSE => {
                    let prev = shared::PAUSED.load(Ordering::Acquire);
                    shared::PAUSED.store(!prev, Ordering::SeqCst);
                    refresh_dashboard_if_open();
                }
                ID_MENU_EXIT => exit_gracefully(hwnd),
                _ => {}
            }
            0
        }
        WM_QUERYENDSESSION => {
            // Cho phép tắt máy/đăng xuất, chưa dừng ở đây (chờ WM_ENDSESSION).
            1
        }
        WM_ENDSESSION => {
            if wparam != 0 {
                UI.with(|u| u.borrow_mut().quitting = true);
                shared::STOP.store(true, Ordering::SeqCst);
                wait_for_backend_done(4_000);
                remove_tray_icon();
            }
            0
        }
        WM_CLOSE => {
            // Vd. `taskkill /IM ramguard.exe` (không /F): thoát gọn như mục "Thoát" trên khay
            // (dừng luồng nền, chờ trả app về bình thường, gỡ biểu tượng, kết thúc vòng lặp).
            exit_gracefully(hwnd);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_TRAY);
            remove_tray_icon();
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ============================================================================
// BẢNG THEO DÕI (DASHBOARD WINDOW)
// ============================================================================

/// Mở mới bảng theo dõi hoặc đưa cửa sổ đang có lên trước.
unsafe fn open_or_focus_dashboard() {
    let existing = UI.with(|u| {
        u.borrow()
            .dash
            .as_ref()
            .map(|d| d.hwnd)
            .unwrap_or(ptr::null_mut())
    });
    if !existing.is_null() {
        if IsIconic(existing) != 0 {
            ShowWindow(existing, SW_RESTORE);
        } else {
            ShowWindow(existing, SW_SHOW);
        }
        SetForegroundWindow(existing);
        return;
    }

    let hinst = UI.with(|u| u.borrow().hinst);
    let class_w = to_wide(DASH_CLASS);
    let title_w = to_wide("RamGuard");
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;

    // Tính kích thước cửa sổ tạm theo DPI hệ thống, sau khi tạo sẽ căn chuẩn theo DPI màn hình chứa cửa sổ.
    let sys_dpi = get_system_dpi();
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: scale_dpi(DASH_LOGICAL_W, sys_dpi),
        bottom: scale_dpi(DASH_LOGICAL_H, sys_dpi),
    };
    AdjustWindowRectExForDpi(&mut rc, style, 0, 0, sys_dpi);
    let win_w = rc.right - rc.left;
    let win_h = rc.bottom - rc.top;

    let (cx, cy) = centered_position(win_w, win_h);

    let hwnd = CreateWindowExW(
        0,
        class_w.as_ptr(),
        title_w.as_ptr(),
        style,
        cx,
        cy,
        win_w,
        win_h,
        ptr::null_mut(),
        ptr::null_mut(),
        hinst,
        ptr::null(),
    );
    if hwnd.is_null() {
        return;
    }

    // Nếu DPI cửa sổ khác DPI hệ thống, điều chỉnh lại kích thước và căn giữa.
    let dpi = get_window_dpi(hwnd);
    if dpi != sys_dpi {
        let mut rc2 = RECT {
            left: 0,
            top: 0,
            right: scale_dpi(DASH_LOGICAL_W, dpi),
            bottom: scale_dpi(DASH_LOGICAL_H, dpi),
        };
        AdjustWindowRectExForDpi(&mut rc2, style, 0, 0, dpi);
        let w2 = rc2.right - rc2.left;
        let h2 = rc2.bottom - rc2.top;
        let (x2, y2) = centered_position(w2, h2);
        SetWindowPos(hwnd, ptr::null_mut(), x2, y2, w2, h2, SWP_NOZORDER);
    }

    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
}

/// Tính tọa độ căn giữa trong vùng làm việc màn hình chính.
unsafe fn centered_position(win_w: i32, win_h: i32) -> (i32, i32) {
    let mut wa: RECT = zeroed();
    if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut RECT as *mut c_void, 0) != 0 {
        let x = wa.left + ((wa.right - wa.left) - win_w) / 2;
        let y = wa.top + ((wa.bottom - wa.top) - win_h) / 2;
        (x.max(wa.left), y.max(wa.top))
    } else {
        (100, 100)
    }
}

/// Helper tạo control con và gắn phông chữ ngay lập tức.
#[allow(clippy::too_many_arguments)]
unsafe fn create_child(
    parent: HWND,
    hinst: HMODULE,
    font: HFONT,
    ex_style: u32,
    class: PCWSTR,
    text: &str,
    style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: u16,
) -> HWND {
    let text_w = to_wide(text);
    let ctrl = CreateWindowExW(
        ex_style,
        class,
        text_w.as_ptr(),
        style,
        x,
        y,
        w,
        h,
        parent,
        id as usize as HMENU,
        hinst,
        ptr::null(),
    );
    if !ctrl.is_null() && !font.is_null() {
        SendMessageW(ctrl, WM_SETFONT, font as usize, 0);
    }
    ctrl
}

/// Khởi tạo toàn bộ control con và trạng thái cho bảng theo dõi.
unsafe fn init_dashboard(hwnd: HWND) {
    let hinst = UI.with(|u| u.borrow().hinst);
    let dpi = get_window_dpi(hwnd);
    let s = |v: i32| scale_dpi(v, dpi);

    // Tạo phông chữ, cọ nền tiêu đề và tải các kích thước biểu tượng.
    let font_ui = create_segoe_font(9, dpi, false);
    let font_title = create_segoe_font(16, dpi, true);
    let header_brush = CreateSolidBrush(HEADER_BG_COLOR);

    let (icon_header, icon_header_owned) = load_app_icon(hinst, s(32));
    let (icon_big, icon_big_owned) = load_app_icon(hinst, s(32));
    let (icon_small, icon_small_owned) = load_app_icon(hinst, s(16));

    if !icon_big.is_null() {
        SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, icon_big as isize);
    }
    if !icon_small.is_null() {
        SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, icon_small as isize);
    }

    let cls_static = to_wide("STATIC");
    let cls_button = to_wide("BUTTON");
    let cls_edit = to_wide("EDIT");

    // ------------------------------------------------------------------------
    // 2. HÀNG THỐNG KÊ (dưới dải tiêu đề y = 0..68)
    // ------------------------------------------------------------------------
    let lbl_ram = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_static.as_ptr(),
        "RAM máy: --%",
        WS_CHILD | WS_VISIBLE | SS_NOPREFIX,
        s(16),
        s(78),
        s(250),
        s(20),
        0,
    );

    let pb_ram = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        PROGRESS_CLASSW,
        "",
        WS_CHILD | WS_VISIBLE,
        s(272),
        s(80),
        s(492),
        s(16),
        0,
    );
    if !pb_ram.is_null() {
        SendMessageW(pb_ram, PBM_SETRANGE32, 0, 100);
    }

    let lbl_freed = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_static.as_ptr(),
        "Đã giải phóng: 0 MB (0 lần trim)",
        WS_CHILD | WS_VISIBLE | SS_NOPREFIX,
        s(16),
        s(104),
        s(420),
        s(20),
        0,
    );

    let lbl_uptime = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_static.as_ptr(),
        "Thời gian chạy: 0 giây",
        WS_CHILD | WS_VISIBLE | SS_NOPREFIX,
        s(446),
        s(104),
        s(318),
        s(20),
        0,
    );

    // ------------------------------------------------------------------------
    // 3. BẢNG LISTVIEW CÁC ỨNG DỤNG ĐANG THEO DÕI
    // ------------------------------------------------------------------------
    let lv_apps = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        WC_LISTVIEWW,
        "",
        WS_CHILD
            | WS_VISIBLE
            | WS_TABSTOP
            | WS_BORDER
            | LVS_REPORT
            | LVS_SINGLESEL
            | LVS_NOSORTHEADER,
        s(16),
        s(132),
        s(748),
        s(168),
        0,
    );
    if !lv_apps.is_null() {
        let ex = (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize;
        SendMessageW(lv_apps, LVM_SETEXTENDEDLISTVIEWSTYLE, ex as usize, ex);

        let cols: [(&str, i32, i32); 5] = [
            ("Ứng dụng", s(175), LVCFMT_LEFT),
            ("Loại", s(110), LVCFMT_LEFT),
            ("Trạng thái", s(260), LVCFMT_LEFT),
            ("RAM", s(95), LVCFMT_RIGHT),
            ("Tiến trình", s(80), LVCFMT_RIGHT),
        ];
        for (idx, (title, width, fmt)) in cols.iter().enumerate() {
            let mut title_w = to_wide(title);
            let mut col: LVCOLUMNW = zeroed();
            col.mask = LVCF_TEXT | LVCF_WIDTH | LVCF_FMT | LVCF_SUBITEM;
            col.fmt = *fmt;
            col.cx = *width;
            col.pszText = title_w.as_mut_ptr() as PWSTR;
            col.iSubItem = idx as i32;
            SendMessageW(
                lv_apps,
                LVM_INSERTCOLUMNW,
                idx,
                &col as *const LVCOLUMNW as isize,
            );
        }
    }

    // ------------------------------------------------------------------------
    // 4. NHÓM CÀI ĐẶT
    // ------------------------------------------------------------------------
    create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_button.as_ptr(),
        "Cài đặt",
        WS_CHILD | WS_VISIBLE | WS_GROUP | (BS_GROUPBOX as u32),
        s(16),
        s(308),
        s(748),
        s(182),
        0,
    );

    let chk_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | (BS_AUTOCHECKBOX as u32);

    // Cột trái (4 tùy chọn)
    let chk_trim = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_button.as_ptr(),
        "Giảm RAM app nền (trim)",
        chk_style,
        s(28),
        s(330),
        s(275),
        s(22),
        ID_CHK_TRIM,
    );
    let chk_eco = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_button.as_ptr(),
        "Efficiency mode cho app nền",
        chk_style,
        s(28),
        s(354),
        s(275),
        s(22),
        ID_CHK_ECO,
    );
    let chk_audio = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_button.as_ptr(),
        "Giữ bình thường khi đang gọi voice",
        chk_style,
        s(28),
        s(378),
        s(275),
        s(22),
        ID_CHK_AUDIO,
    );
    let chk_game_mode = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_button.as_ptr(),
        "Chế độ chơi game (LoL, FC Online)",
        chk_style,
        s(28),
        s(402),
        s(275),
        s(22),
        ID_CHK_GAME_MODE,
    );

    // Cột phải (3 tùy chọn)
    let chk_tray = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_button.as_ptr(),
        "Giảm RAM AI app khi bấm X (Claude, Gemini, Antigravity)",
        chk_style,
        s(312),
        s(330),
        s(442),
        s(22),
        ID_CHK_TRAY,
    );
    let chk_ai = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_button.as_ptr(),
        "AI tự quản lý (Antigravity)",
        chk_style,
        s(312),
        s(354),
        s(442),
        s(22),
        ID_CHK_AI,
    );
    let chk_autostart = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_button.as_ptr(),
        "Khởi động cùng Windows",
        chk_style,
        s(312),
        s(378),
        s(442),
        s(22),
        ID_CHK_AUTOSTART,
    );

    // Hai ô nhập số kèm nút tăng/giảm (UpDown buddy)
    create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_static.as_ptr(),
        "Giới hạn RAM mỗi app nền (MB, 0 = tắt):",
        WS_CHILD | WS_VISIBLE | SS_NOPREFIX,
        s(28),
        s(435),
        s(290),
        s(20),
        0,
    );
    let edt_cap = create_child(
        hwnd,
        hinst,
        font_ui,
        WS_EX_CLIENTEDGE,
        cls_edit.as_ptr(),
        "0",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | (ES_NUMBER as u32),
        s(324),
        s(432),
        s(86),
        s(22),
        ID_EDT_CAP,
    );
    let ud_cap = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        UPDOWN_CLASSW,
        "",
        WS_CHILD | WS_VISIBLE | UDS_SETBUDDYINT | UDS_ALIGNRIGHT | UDS_ARROWKEYS | UDS_NOTHOUSANDS,
        0,
        0,
        0,
        0,
        ID_UD_CAP,
    );
    if !ud_cap.is_null() && !edt_cap.is_null() {
        SendMessageW(ud_cap, UDM_SETBUDDY, edt_cap as usize, 0);
        SendMessageW(ud_cap, UDM_SETRANGE32, 0, 4000);
    }

    create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_static.as_ptr(),
        "Chỉ trim theo nhịp khi RAM máy ≥ (%):",
        WS_CHILD | WS_VISIBLE | SS_NOPREFIX,
        s(28),
        s(463),
        s(290),
        s(20),
        0,
    );
    let edt_trim_above = create_child(
        hwnd,
        hinst,
        font_ui,
        WS_EX_CLIENTEDGE,
        cls_edit.as_ptr(),
        "0",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | (ES_NUMBER as u32),
        s(324),
        s(460),
        s(86),
        s(22),
        ID_EDT_TRIM_ABOVE,
    );
    let ud_trim_above = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        UPDOWN_CLASSW,
        "",
        WS_CHILD | WS_VISIBLE | UDS_SETBUDDYINT | UDS_ALIGNRIGHT | UDS_ARROWKEYS | UDS_NOTHOUSANDS,
        0,
        0,
        0,
        0,
        ID_UD_TRIM_ABOVE,
    );
    if !ud_trim_above.is_null() && !edt_trim_above.is_null() {
        SendMessageW(ud_trim_above, UDM_SETBUDDY, edt_trim_above as usize, 0);
        SendMessageW(ud_trim_above, UDM_SETRANGE32, 0, 100);
    }

    // Nút Tạm dừng / Tiếp tục
    let paused = shared::PAUSED.load(Ordering::Acquire);
    let btn_pause = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_button.as_ptr(),
        if paused { "Tiếp tục" } else { "Tạm dừng" },
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | (BS_PUSHBUTTON as u32),
        s(612),
        s(444),
        s(138),
        s(32),
        ID_BTN_PAUSE,
    );

    // ------------------------------------------------------------------------
    // 5. TRẠNG THÁI AI
    // ------------------------------------------------------------------------
    let lbl_ai = create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_static.as_ptr(),
        "AI: ",
        WS_CHILD | WS_VISIBLE | SS_NOPREFIX | SS_ENDELLIPSIS,
        s(16),
        s(498),
        s(748),
        s(20),
        0,
    );

    // ------------------------------------------------------------------------
    // 6. NHẬT KÝ
    // ------------------------------------------------------------------------
    create_child(
        hwnd,
        hinst,
        font_ui,
        0,
        cls_static.as_ptr(),
        "Nhật ký",
        WS_CHILD | WS_VISIBLE | SS_NOPREFIX,
        s(16),
        s(524),
        s(200),
        s(18),
        0,
    );

    let edt_log = create_child(
        hwnd,
        hinst,
        font_ui,
        WS_EX_CLIENTEDGE,
        cls_edit.as_ptr(),
        "",
        WS_CHILD
            | WS_VISIBLE
            | WS_TABSTOP
            | WS_VSCROLL
            | (ES_MULTILINE as u32)
            | (ES_READONLY as u32)
            | (ES_AUTOVSCROLL as u32),
        s(16),
        s(544),
        s(748),
        s(102),
        0,
    );
    if !edt_log.is_null() {
        // Mở rộng giới hạn ký tự của ô nhật ký để 300 dòng log không bị cắt.
        SendMessageW(edt_log, EM_SETLIMITTEXT, 0, 0);
    }

    // Lưu trạng thái bảng theo dõi.
    let state = DashState {
        hwnd,
        dpi,
        font_ui,
        font_title,
        header_brush,
        icon_header,
        icon_header_owned,
        icon_big,
        icon_big_owned,
        icon_small,
        icon_small_owned,
        pb_ram,
        lbl_ram,
        lbl_freed,
        lbl_uptime,
        lv_apps,
        chk_trim,
        chk_eco,
        chk_audio,
        chk_game_mode,
        chk_tray,
        chk_ai,
        chk_autostart,
        edt_cap,
        ud_cap,
        edt_trim_above,
        ud_trim_above,
        btn_pause,
        lbl_ai,
        edt_log,
        cached_rows: Vec::new(),
        last_log_gen: u64::MAX,
        last_header_status: String::new(),
        last_paused: paused,
        initializing: true,
    };

    UI.with(|u| u.borrow_mut().dash = Some(state));

    // Nạp giá trị cài đặt ban đầu từ shared::toggles().
    populate_controls_from_toggles();
    UI.with(|u| {
        if let Some(d) = u.borrow_mut().dash.as_mut() {
            d.initializing = false;
        }
    });

    // Làm mới dữ liệu lần đầu và bật bộ định thời 1500 ms.
    refresh_dashboard_if_open();
    SetTimer(hwnd, TIMER_DASH, REFRESH_MS, None);
}

/// Đổ giá trị từ `shared::toggles()` vào các checkbox và ô số.
unsafe fn populate_controls_from_toggles() {
    let t = shared::toggles();
    let handles = UI.with(|u| {
        u.borrow().dash.as_ref().map(|d| {
            (
                d.chk_trim,
                d.chk_eco,
                d.chk_audio,
                d.chk_game_mode,
                d.chk_tray,
                d.chk_ai,
                d.chk_autostart,
                d.ud_cap,
                d.edt_cap,
                d.ud_trim_above,
                d.edt_trim_above,
            )
        })
    });
    let Some((
        chk_trim,
        chk_eco,
        chk_audio,
        chk_game_mode,
        chk_tray,
        chk_ai,
        chk_autostart,
        ud_cap,
        edt_cap,
        ud_trim_above,
        edt_trim_above,
    )) = handles
    else {
        return;
    };

    let set_chk = |h: HWND, v: bool| {
        if !h.is_null() {
            let st = if v { BST_CHECKED } else { BST_UNCHECKED } as usize;
            SendMessageW(h, BM_SETCHECK, st, 0);
        }
    };
    set_chk(chk_trim, t.trim);
    set_chk(chk_eco, t.eco);
    set_chk(chk_audio, t.audio);
    set_chk(chk_game_mode, t.game_mode);
    set_chk(chk_tray, t.tray);
    set_chk(chk_ai, t.ai);
    set_chk(chk_autostart, t.autostart);

    let cap = t.cap_mb.min(4000) as i32;
    let trim_above = t.trim_above.min(100) as i32;
    if !ud_cap.is_null() {
        SendMessageW(ud_cap, UDM_SETPOS32, 0, cap as isize);
    }
    if !edt_cap.is_null() {
        set_window_text_str(edt_cap, &cap.to_string());
    }
    if !ud_trim_above.is_null() {
        SendMessageW(ud_trim_above, UDM_SETPOS32, 0, trim_above as isize);
    }
    if !edt_trim_above.is_null() {
        set_window_text_str(edt_trim_above, &trim_above.to_string());
    }
}

/// Đọc toàn bộ control cài đặt, kẹp giá trị hợp lệ, lưu vào `shared::set_toggles`
/// và cập nhật Registry khởi động cùng Windows nếu `autostart` thay đổi.
unsafe fn sync_toggles_from_controls() {
    let info = UI.with(|u| {
        let b = u.borrow();
        let d = b.dash.as_ref()?;
        if d.initializing {
            return None;
        }
        Some((
            d.chk_trim,
            d.chk_eco,
            d.chk_audio,
            d.chk_game_mode,
            d.chk_tray,
            d.chk_ai,
            d.chk_autostart,
            d.edt_cap,
            d.ud_cap,
            d.edt_trim_above,
            d.ud_trim_above,
        ))
    });
    let Some((
        chk_trim,
        chk_eco,
        chk_audio,
        chk_game_mode,
        chk_tray,
        chk_ai,
        chk_autostart,
        edt_cap,
        ud_cap,
        edt_trim_above,
        ud_trim_above,
    )) = info
    else {
        return;
    };

    let is_checked = |h: HWND| -> bool {
        !h.is_null() && SendMessageW(h, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED
    };

    let old = shared::toggles();

    let raw_cap = get_window_text_string(edt_cap);
    let cap_mb = raw_cap
        .trim()
        .parse::<u64>()
        .unwrap_or(old.cap_mb)
        .min(4000);
    // Nếu người dùng gõ vượt biên hoặc để trống, ghi lại số đã kẹp vào ô nhập.
    let cap_str = cap_mb.to_string();
    if raw_cap.trim() != cap_str {
        if !ud_cap.is_null() {
            SendMessageW(ud_cap, UDM_SETPOS32, 0, cap_mb as isize);
        }
        if !edt_cap.is_null() {
            set_window_text_str(edt_cap, &cap_str);
        }
    }

    let raw_above = get_window_text_string(edt_trim_above);
    let trim_above = raw_above
        .trim()
        .parse::<u32>()
        .unwrap_or(old.trim_above)
        .min(100);
    let above_str = trim_above.to_string();
    if raw_above.trim() != above_str {
        if !ud_trim_above.is_null() {
            SendMessageW(ud_trim_above, UDM_SETPOS32, 0, trim_above as isize);
        }
        if !edt_trim_above.is_null() {
            set_window_text_str(edt_trim_above, &above_str);
        }
    }

    let new_toggles = Toggles {
        trim: is_checked(chk_trim),
        eco: is_checked(chk_eco),
        audio: is_checked(chk_audio),
        game_mode: is_checked(chk_game_mode),
        tray: is_checked(chk_tray),
        ai: is_checked(chk_ai),
        cap_mb,
        trim_above,
        autostart: is_checked(chk_autostart),
    };

    let autostart_changed = new_toggles.autostart != old.autostart;
    shared::set_toggles(new_toggles.clone());
    if autostart_changed {
        apply_autostart(new_toggles.autostart);
    }
}

/// Làm mới các phần 2–6 (và dải tiêu đề nếu đổi trạng thái) khi bảng theo dõi đang mở.
unsafe fn refresh_dashboard_if_open() {
    let handles = UI.with(|u| {
        u.borrow().dash.as_ref().map(|d| {
            (
                d.hwnd,
                d.dpi,
                d.pb_ram,
                d.lbl_ram,
                d.lbl_freed,
                d.lbl_uptime,
                d.lv_apps,
                d.btn_pause,
                d.lbl_ai,
                d.edt_log,
                d.last_log_gen,
                d.last_header_status.clone(),
                d.last_paused,
                d.cached_rows.clone(),
            )
        })
    });
    let Some((
        hwnd,
        dpi,
        pb_ram,
        lbl_ram,
        lbl_freed,
        lbl_uptime,
        lv_apps,
        btn_pause,
        lbl_ai,
        edt_log,
        last_log_gen,
        last_header_status,
        last_paused,
        mut cached_rows,
    )) = handles
    else {
        return;
    };

    let snap = shared::snapshot();
    let paused = shared::PAUSED.load(Ordering::Acquire);

    // 1. Dải tiêu đề & nút Tạm dừng (chỉ vẽ lại khi thực sự đổi).
    let header_status = build_header_status(&snap, paused);
    if header_status != last_header_status {
        let mut rc: RECT = zeroed();
        GetClientRect(hwnd, &mut rc);
        rc.bottom = scale_dpi(HEADER_LOGICAL_H, dpi);
        InvalidateRect(hwnd, &rc, 0);
    }
    if paused != last_paused && !btn_pause.is_null() {
        set_window_text_str(btn_pause, if paused { "Tiếp tục" } else { "Tạm dừng" });
    }

    // 2. Hàng thống kê RAM, dung lượng đã giải phóng và thời gian chạy.
    let load = snap.ram_load.min(100);
    if !pb_ram.is_null() {
        SendMessageW(pb_ram, PBM_SETPOS, load as usize, 0);
    }
    if !lbl_ram.is_null() {
        let ram_text = format!(
            "RAM máy: {}% ({:.1} / {:.1} GB)",
            load,
            snap.ram_used_mb as f64 / 1024.0,
            snap.ram_total_mb as f64 / 1024.0
        );
        set_window_text_str(lbl_ram, &ram_text);
    }
    if !lbl_freed.is_null() {
        let freed_text = format!(
            "Đã giải phóng: {} ({} lần trim)",
            format_ram_mb(snap.freed_mb),
            snap.trims
        );
        set_window_text_str(lbl_freed, &freed_text);
    }
    if !lbl_uptime.is_null() {
        let uptime_text = format!("Thời gian chạy: {}", format_uptime(snap.uptime_secs));
        set_window_text_str(lbl_uptime, &uptime_text);
    }

    // 3. Bảng ListView: cập nhật tại chỗ, chỉ sửa ô thay đổi để không nhấp nháy.
    let new_rows: Vec<[String; 5]> = if snap.rows.is_empty() {
        vec![[
            String::from("(chưa thấy app nào đang chạy)"),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ]]
    } else {
        snap.rows
            .iter()
            .map(|r| {
                [
                    r.name.clone(),
                    r.kind.clone(),
                    r.status.clone(),
                    format!("{} MB", r.ram_mb),
                    r.procs.to_string(),
                ]
            })
            .collect()
    };

    if !lv_apps.is_null() {
        let old_len = cached_rows.len();
        let new_len = new_rows.len();

        // Thêm dòng mới nếu danh sách dài ra.
        for i in old_len..new_len {
            let mut col0_w = to_wide(&new_rows[i][0]);
            let mut item: LVITEMW = zeroed();
            item.mask = LVIF_TEXT;
            item.iItem = i as i32;
            item.iSubItem = 0;
            item.pszText = col0_w.as_mut_ptr() as PWSTR;
            SendMessageW(
                lv_apps,
                LVM_INSERTITEMW,
                0,
                &item as *const LVITEMW as isize,
            );
            for col in 1..5 {
                if !new_rows[i][col].is_empty() {
                    lv_set_cell(lv_apps, i as i32, col as i32, &new_rows[i][col]);
                }
            }
        }

        // Xóa bớt dòng thừa từ cuối lên.
        if new_len < old_len {
            for i in (new_len..old_len).rev() {
                SendMessageW(lv_apps, LVM_DELETEITEM, i, 0);
            }
        }

        // Cập nhật từng ô đã thay đổi ở phần dòng giữ lại.
        for i in 0..old_len.min(new_len) {
            for col in 0..5 {
                if new_rows[i][col] != cached_rows[i][col] {
                    lv_set_cell(lv_apps, i as i32, col as i32, &new_rows[i][col]);
                }
            }
        }
    }
    cached_rows = new_rows;

    // 5. Nhãn trạng thái AI.
    if !lbl_ai.is_null() {
        let ai_text = format!("AI: {}", snap.ai_status);
        set_window_text_str(lbl_ai, &ai_text);
    }

    // 6. Nhật ký: chỉ ghi lại khi LOG_GEN đổi rồi cuộn xuống dòng cuối.
    let cur_log_gen = shared::LOG_GEN.load(Ordering::Acquire);
    let mut updated_log_gen = last_log_gen;
    if cur_log_gen != last_log_gen && !edt_log.is_null() {
        let joined = shared::log_lines().join("\r\n");
        let joined_w = to_wide(&joined);
        SetWindowTextW(edt_log, joined_w.as_ptr());
        // Số đơn vị UTF-16 không tính NUL kết thúc.
        let end_pos = joined_w.len().saturating_sub(1);
        SendMessageW(edt_log, EM_SETSEL, end_pos, end_pos as isize);
        SendMessageW(edt_log, EM_SCROLLCARET, 0, 0);
        updated_log_gen = cur_log_gen;
    }

    // Lưu lại bộ đệm vào DashState.
    UI.with(|u| {
        if let Some(d) = u.borrow_mut().dash.as_mut() {
            d.cached_rows = cached_rows;
            d.last_log_gen = updated_log_gen;
            d.last_header_status = header_status;
            d.last_paused = paused;
        }
    });
}

/// Đặt nội dung một ô (dòng `row`, cột `col`) trong ListView.
unsafe fn lv_set_cell(lv: HWND, row: i32, col: i32, text: &str) {
    let mut text_w = to_wide(text);
    let mut item: LVITEMW = zeroed();
    item.iSubItem = col;
    item.pszText = text_w.as_mut_ptr() as PWSTR;
    SendMessageW(
        lv,
        LVM_SETITEMTEXTW,
        row as usize,
        &item as *const LVITEMW as isize,
    );
}

/// Vẽ dải tiêu đề màu xanh ngọc ở phía trên cửa sổ bảng theo dõi.
unsafe fn paint_dashboard_header(hwnd: HWND) {
    let info = UI.with(|u| {
        u.borrow().dash.as_ref().map(|d| {
            (
                d.dpi,
                d.header_brush,
                d.font_title,
                d.font_ui,
                d.icon_header,
            )
        })
    });

    let mut ps: PAINTSTRUCT = zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    if hdc.is_null() {
        return;
    }

    if let Some((dpi, header_brush, font_title, font_ui, icon_header)) = info {
        let s = |v: i32| scale_dpi(v, dpi);
        let mut client: RECT = zeroed();
        GetClientRect(hwnd, &mut client);

        let header_rc = RECT {
            left: 0,
            top: 0,
            right: client.right,
            bottom: s(HEADER_LOGICAL_H),
        };
        if !header_brush.is_null() {
            FillRect(hdc, &header_rc, header_brush);
        }

        // Biểu tượng 32 px bên trái dải tiêu đề.
        if !icon_header.is_null() {
            let icon_px = s(32);
            DrawIconEx(
                hdc,
                s(16),
                s(18),
                icon_header,
                icon_px,
                icon_px,
                0,
                ptr::null_mut(),
                DI_NORMAL,
            );
        }

        SetBkMode(hdc, TRANSPARENT as i32);

        // Chữ tiêu đề "RamGuard" cỡ 16pt đậm.
        let old_font = if !font_title.is_null() {
            SelectObject(hdc, font_title as HGDIOBJ)
        } else {
            ptr::null_mut()
        };
        SetTextColor(hdc, HEADER_TITLE_COLOR);
        let mut title_rc = RECT {
            left: s(60),
            top: s(10),
            right: client.right - s(16),
            bottom: s(38),
        };
        let title_w = to_wide("RamGuard");
        DrawTextW(
            hdc,
            title_w.as_ptr(),
            -1,
            &mut title_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        // Dòng trạng thái bên dưới tiêu đề.
        if !font_ui.is_null() {
            SelectObject(hdc, font_ui as HGDIOBJ);
        }
        SetTextColor(hdc, HEADER_SUB_COLOR);
        let snap = shared::snapshot();
        let paused = shared::PAUSED.load(Ordering::Acquire);
        let status_text = build_header_status(&snap, paused);
        let status_w = to_wide(&status_text);
        let mut sub_rc = RECT {
            left: s(60),
            top: s(39),
            right: client.right - s(16),
            bottom: s(60),
        };
        DrawTextW(
            hdc,
            status_w.as_ptr(),
            -1,
            &mut sub_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );

        if !old_font.is_null() {
            SelectObject(hdc, old_font);
        }
    }

    EndPaint(hwnd, &ps);
}

/// Giải phóng tài nguyên GDI/Icon khi bảng theo dõi bị hủy.
unsafe fn destroy_dashboard_resources(hwnd: HWND) {
    KillTimer(hwnd, TIMER_DASH);

    let dash = UI.with(|u| u.borrow_mut().dash.take());
    if let Some(d) = dash {
        if !d.font_ui.is_null() {
            DeleteObject(d.font_ui as HGDIOBJ);
        }
        if !d.font_title.is_null() {
            DeleteObject(d.font_title as HGDIOBJ);
        }
        if !d.header_brush.is_null() {
            DeleteObject(d.header_brush as HGDIOBJ);
        }
        if d.icon_header_owned && !d.icon_header.is_null() {
            DestroyIcon(d.icon_header);
        }
        if d.icon_big_owned && !d.icon_big.is_null() {
            DestroyIcon(d.icon_big);
        }
        if d.icon_small_owned && !d.icon_small.is_null() {
            DestroyIcon(d.icon_small);
        }
    }
}

/// Hàm xử lý thông điệp cho cửa sổ bảng theo dõi.
unsafe extern "system" fn dash_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            init_dashboard(hwnd);
            0
        }
        WM_PAINT => {
            paint_dashboard_header(hwnd);
            0
        }
        WM_TIMER => {
            if wparam == TIMER_DASH {
                refresh_dashboard_if_open();
            }
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as u16;
            let code = ((wparam >> 16) & 0xFFFF) as u32;

            // Phím Escape qua IsDialogMessageW sẽ gửi IDCANCEL -> đóng bảng theo dõi.
            if id == IDCANCEL as u16 {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                return 0;
            }

            if code == BN_CLICKED {
                match id {
                    ID_CHK_TRIM
                    | ID_CHK_ECO
                    | ID_CHK_AUDIO
                    | ID_CHK_GAME_MODE
                    | ID_CHK_TRAY
                    | ID_CHK_AI
                    | ID_CHK_AUTOSTART => {
                        sync_toggles_from_controls();
                    }
                    ID_BTN_PAUSE => {
                        let prev = shared::PAUSED.load(Ordering::Acquire);
                        shared::PAUSED.store(!prev, Ordering::SeqCst);
                        refresh_dashboard_if_open();
                    }
                    _ => {}
                }
            } else if code == EN_KILLFOCUS && (id == ID_EDT_CAP || id == ID_EDT_TRIM_ABOVE) {
                sync_toggles_from_controls();
            }
            0
        }
        WM_NOTIFY => {
            if lparam == 0 {
                return 0;
            }
            let hdr = &*(lparam as *const NMHDR);
            if hdr.code == UDN_DELTAPOS {
                let nmud = &*(lparam as *const NMUPDOWN);
                if hdr.idFrom == ID_UD_CAP as usize {
                    let handles = UI.with(|u| {
                        u.borrow()
                            .dash
                            .as_ref()
                            .map(|d| (d.edt_cap, d.ud_cap))
                    });
                    if let Some((edt, ud)) = handles {
                        let cur = get_window_text_string(edt)
                            .trim()
                            .parse::<i32>()
                            .unwrap_or(nmud.iPos);
                        // Bước nhảy 50 MB trong khoảng 0..=4000.
                        let next = (cur + nmud.iDelta * 50).clamp(0, 4000);
                        SendMessageW(ud, UDM_SETPOS32, 0, next as isize);
                        set_window_text_str(edt, &next.to_string());
                        sync_toggles_from_controls();
                        return 1;
                    }
                } else if hdr.idFrom == ID_UD_TRIM_ABOVE as usize {
                    let handles = UI.with(|u| {
                        u.borrow()
                            .dash
                            .as_ref()
                            .map(|d| (d.edt_trim_above, d.ud_trim_above))
                    });
                    if let Some((edt, ud)) = handles {
                        let cur = get_window_text_string(edt)
                            .trim()
                            .parse::<i32>()
                            .unwrap_or(nmud.iPos);
                        let next = (cur + nmud.iDelta).clamp(0, 100);
                        SendMessageW(ud, UDM_SETPOS32, 0, next as isize);
                        set_window_text_str(edt, &next.to_string());
                        sync_toggles_from_controls();
                        return 1;
                    }
                }
            }
            0
        }
        WM_CLOSE => {
            // Đóng bảng theo dõi là hủy hẳn cửa sổ để giải phóng RAM, khay hệ thống vẫn chạy.
            DestroyWindow(hwnd);
            let should_notify = UI.with(|u| {
                let mut s = u.borrow_mut();
                if !s.balloon_shown && !s.quitting {
                    s.balloon_shown = true;
                    true
                } else {
                    false
                }
            });
            if should_notify {
                show_tray_balloon(
                    "RamGuard vẫn đang chạy",
                    "RamGuard chạy ngầm dưới khay để theo dõi. Bấm vào biểu tượng để mở lại.",
                );
            }
            0
        }
        WM_DESTROY => {
            destroy_dashboard_resources(hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
