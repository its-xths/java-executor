#![allow(non_snake_case)]
#![allow(clippy::missing_safety_doc)]

use std::ffi::{c_void, OsStr, OsString};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::Instant;

#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

type BOOL = i32;
type BYTE = u8;
type WORD = u16;
type DWORD = u32;
type UINT = u32;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type HWND = *mut c_void;
type HINSTANCE = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HBRUSH = *mut c_void;
type HFONT = *mut c_void;
type HDC = *mut c_void;
type HGDIOBJ = *mut c_void;
type HANDLE = *mut c_void;
type HMENU = *mut c_void;
type LPCWSTR = *const u16;
type LPWSTR = *mut u16;

type WndProc = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;
type SubclassProc = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM, usize, usize) -> LRESULT>;

#[repr(C)]
struct WNDCLASSW {
    style: UINT,
    lpfnWndProc: WndProc,
    cbClsExtra: i32,
    cbWndExtra: i32,
    hInstance: HINSTANCE,
    hIcon: HICON,
    hCursor: HCURSOR,
    hbrBackground: HBRUSH,
    lpszMenuName: LPCWSTR,
    lpszClassName: LPCWSTR,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct DRAWITEMSTRUCT {
    ctl_type: UINT,
    ctl_id: UINT,
    item_id: UINT,
    item_action: UINT,
    item_state: UINT,
    hwnd_item: HWND,
    h_dc: HDC,
    rc_item: RECT,
    item_data: usize,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(class: *const WNDCLASSW) -> WORD;
    fn CreateWindowExW(
        ex_style: DWORD,
        class_name: LPCWSTR,
        window_name: LPCWSTR,
        style: DWORD,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: HWND,
        menu: HMENU,
        instance: HINSTANCE,
        param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
    fn SendMessageW(hwnd: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
    fn PostMessageW(hwnd: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> BOOL;
    fn ShowWindow(hwnd: HWND, command: i32) -> BOOL;
    fn UpdateWindow(hwnd: HWND) -> BOOL;
    fn DestroyWindow(hwnd: HWND) -> BOOL;
    fn MoveWindow(hwnd: HWND, x: i32, y: i32, width: i32, height: i32, repaint: BOOL) -> BOOL;
    fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> BOOL;
    fn SetWindowTextW(hwnd: HWND, text: LPCWSTR) -> BOOL;
    fn GetWindowTextW(hwnd: HWND, text: LPWSTR, max_count: i32) -> i32;
    fn GetWindowTextLengthW(hwnd: HWND) -> i32;
    fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: BOOL) -> BOOL;
    fn IsWindow(hwnd: HWND) -> BOOL;
    fn GetWindow(hwnd: HWND, command: UINT) -> HWND;
    fn GetParent(hwnd: HWND) -> HWND;
    fn GetDlgCtrlID(hwnd: HWND) -> i32;
    fn GetDlgItem(hwnd: HWND, id: i32) -> HWND;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, dc: HDC) -> i32;
    fn DrawTextW(dc: HDC, text: LPCWSTR, count: i32, rect: *mut RECT, format: UINT) -> i32;
    fn SetFocus(hwnd: HWND) -> HWND;
    fn EnableWindow(hwnd: HWND, enable: BOOL) -> BOOL;
    fn GetKeyState(key: i32) -> i16;
}

#[link(name = "comctl32")]
extern "system" {
    fn SetWindowSubclass(hwnd: HWND, callback: SubclassProc, subclass_id: usize, reference_data: usize) -> BOOL;
    fn DefSubclassProc(hwnd: HWND, message: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: DWORD) -> HBRUSH;
    fn DeleteObject(object: HGDIOBJ) -> BOOL;
    fn SetTextColor(dc: HDC, color: DWORD) -> DWORD;
    fn SetBkColor(dc: HDC, color: DWORD) -> DWORD;
    fn FillRect(dc: HDC, rect: *const RECT, brush: HBRUSH) -> i32;
    fn FrameRect(dc: HDC, rect: *const RECT, brush: HBRUSH) -> i32;
    fn SelectObject(dc: HDC, object: HGDIOBJ) -> HGDIOBJ;
    fn SetBkMode(dc: HDC, mode: i32) -> i32;
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: DWORD,
        underline: DWORD,
        strike_out: DWORD,
        charset: DWORD,
        output_precision: DWORD,
        clip_precision: DWORD,
        quality: DWORD,
        pitch_and_family: DWORD,
        face_name: LPCWSTR,
    ) -> HFONT;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(hwnd: HWND, operation: LPCWSTR, file: LPCWSTR, parameters: LPCWSTR, directory: LPCWSTR, show_command: i32) -> HINSTANCE;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleExW(flags: DWORD, module_name: LPCWSTR, module: *mut HINSTANCE) -> BOOL;
    fn LoadLibraryW(file_name: LPCWSTR) -> HINSTANCE;
    fn OpenProcess(access: DWORD, inherit: BOOL, process_id: DWORD) -> HANDLE;
    fn TerminateProcess(process: HANDLE, exit_code: UINT) -> BOOL;
    fn CloseHandle(handle: HANDLE) -> BOOL;
}

#[repr(C)]
#[derive(Clone, Copy)]
struct NppData {
    npp_handle: HWND,
    scintilla_main: HWND,
    scintilla_second: HWND,
}

#[repr(C)]
struct ShortcutKey {
    is_ctrl: bool,
    is_alt: bool,
    is_shift: bool,
    key: BYTE,
}

type PluginCommand = Option<extern "system" fn()>;

#[repr(C)]
struct FuncItem {
    item_name: [u16; 64],
    func: PluginCommand,
    cmd_id: i32,
    init2check: bool,
    shortcut: *mut ShortcutKey,
}

#[repr(C)]
struct DockingData {
    h_client: HWND,
    psz_name: LPCWSTR,
    dlg_id: i32,
    u_mask: UINT,
    h_icon_tab: HICON,
    psz_add_info: LPCWSTR,
    rc_float: RECT,
    i_prev_cont: i32,
    psz_module_name: LPCWSTR,
}

#[repr(C)]
struct NotifyHeader {
    hwnd_from: HWND,
    id_from: usize,
    code: UINT,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct NppDarkModeColors {
    background: DWORD,
    softer_background: DWORD,
    hot_background: DWORD,
    pure_background: DWORD,
    error_background: DWORD,
    text: DWORD,
    darker_text: DWORD,
    disabled_text: DWORD,
    link_text: DWORD,
    edge: DWORD,
    hot_edge: DWORD,
    disabled_edge: DWORD,
}

const NPPM_DMMREGASDCKDLG: UINT = 2057;
const NPPM_DMMSHOW: UINT = 2054;
const NPPM_GETCURRENTSCINTILLA: UINT = 2028;
const NPPM_DOOPEN: UINT = 2101;
const NPPM_GETCURRENTBUFFERID: UINT = 2084;
const NPPM_GETBUFFERENCODING: UINT = 2090;
const NPPM_GETFULLCURRENTPATH: UINT = 4025;
const NPPM_ISDARKMODEENABLED: UINT = 2131;
const NPPM_GETDARKMODECOLORS: UINT = 2132;

const NPPN_READY: UINT = 1001;
const NPPN_SHUTDOWN: UINT = 1009;
const NPPN_DARKMODECHANGED: UINT = 1027;

const SCI_GETTEXT: UINT = 2182;
const SCI_GETTEXTLENGTH: UINT = 2183;

const DWS_DF_CONT_BOTTOM: UINT = 3 << 28;
const DWS_USEOWNDARKMODE: UINT = 0x0000_0008;

const WM_CREATE: UINT = 0x0001;
const WM_DESTROY: UINT = 0x0002;
const WM_SIZE: UINT = 0x0005;
const WM_PAINT: UINT = 0x000F;
const WM_KEYDOWN: UINT = 0x0100;
const WM_CHAR: UINT = 0x0102;
const WM_MOUSEWHEEL: UINT = 0x020A;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_SETFONT: UINT = 0x0030;
const WM_GETFONT: UINT = 0x0031;
const WM_COMMAND: UINT = 0x0111;
const WM_CTLCOLOREDIT: UINT = 0x0133;
const WM_CTLCOLORSTATIC: UINT = 0x0138;
const WM_CTLCOLORBTN: UINT = 0x0135;
const WM_APP: UINT = 0x8000;
const WM_APP_LOG: UINT = WM_APP + 1;
const WM_APP_STATUS: UINT = WM_APP + 2;
const WM_APP_THEME: UINT = WM_APP + 3;
const WM_APP_OUTPUT: UINT = WM_APP + 4;
const WM_APP_INPUT_STATE: UINT = WM_APP + 5;
const WM_APP_ZOOM: UINT = WM_APP + 6;
const WM_DRAWITEM: UINT = 0x002B;
const WM_GETTEXTLENGTH: UINT = 0x000E;
const EM_SETSEL: UINT = 0x00B1;
const EM_REPLACESEL: UINT = 0x00C2;
const EM_SETLIMITTEXT: UINT = 0x00C5;
const EM_LINESCROLL: UINT = 0x00B6;
const EM_SCROLLCARET: UINT = 0x00B7;
const EM_SETCHARFORMAT: UINT = 0x0444;
const EM_SETBKGNDCOLOR: UINT = 0x0443;
const EM_EXLIMITTEXT: UINT = 0x0435;
const CFM_SIZE: DWORD = 0x0008_0000;
const SCF_ALL: WPARAM = 0x0004;
const ES_WANTRETURN: DWORD = 0x1000;
const WS_BORDER: DWORD = 0x0080_0000;
const VK_RETURN: WPARAM = 0x0D;
const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const SW_SHOWNORMAL: i32 = 1;
const DT_NOPREFIX: UINT = 0x0800;
const SCI_GETCURRENTPOS: UINT = 2008;
const SCI_INSERTTEXT: UINT = 2003;
const SCF_SELECTION: WPARAM = 1;
const CFM_COLOR: DWORD = 0x4000_0000;
const BS_OWNERDRAW: DWORD = 0x000B;
const DT_CENTER: UINT = 0x0001;
const DT_VCENTER: UINT = 0x0004;
const DT_SINGLELINE: UINT = 0x0020;
const DT_END_ELLIPSIS: UINT = 0x8000;
const DT_WORDBREAK: UINT = 0x0010;
const TRANSPARENT: i32 = 1;
const ODS_FOCUS: UINT = 0x0010;
const ODS_SELECTED: UINT = 0x0001;
const ODS_DISABLED: UINT = 0x0004;

const WS_CHILD: DWORD = 0x4000_0000;
const WS_VISIBLE: DWORD = 0x1000_0000;
const WS_CLIPSIBLINGS: DWORD = 0x0400_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
const WS_VSCROLL: DWORD = 0x0020_0000;
const WS_HSCROLL: DWORD = 0x0010_0000;
const WS_TABSTOP: DWORD = 0x0001_0000;
const ES_MULTILINE: DWORD = 0x0004;
const ES_AUTOVSCROLL: DWORD = 0x0040;
const ES_AUTOHSCROLL: DWORD = 0x0080;
const ES_READONLY: DWORD = 0x0800;
const BS_PUSHBUTTON: DWORD = 0x0000;
const SW_SHOW: i32 = 5;
const FW_NORMAL: i32 = 400;
const PROCESS_TERMINATE: DWORD = 0x0001;

const CMD_UI_COMPILE: u16 = 1001;
const CMD_UI_RUN: u16 = 1002;
const CMD_UI_BUILD_RUN: u16 = 1003;
const CMD_UI_CLEAR: u16 = 1004;
const CMD_UI_STOP: u16 = 1005;
const CMD_UI_TEMPLATE: u16 = 1006;
const CMD_UI_SEND: u16 = 1007;
const CMD_UI_SOURCE: u16 = 1008;
const CMD_UI_INPUT: u16 = 1010;
const CMD_UI_OUTPUT: u16 = 1020;
const CMD_UI_TITLE: u16 = 1021;
const CMD_UI_STATUS: u16 = 1022;

const MENU_SHOW_CONSOLE_INDEX: usize = 3;
const MENU_ITEM_COUNT: i32 = 7;

const CLASS_NAME: &[u16] = &[
    74, 97, 118, 97, 69, 120, 101, 99, 117, 116, 111, 114, 67, 111, 110, 115, 111, 108, 101, 0,
];
const PANEL_TITLE: &[u16] = &[
    74, 97, 118, 97, 32, 69, 120, 101, 99, 117, 116, 111, 114, 0,
];
const MODULE_NAME: &[u16] = &[
    74, 97, 118, 97, 69, 120, 101, 99, 117, 116, 111, 114, 46, 100, 108, 108, 0,
];
const PLUGIN_NAME: &[u16] = &[
    74, 97, 118, 97, 32, 69, 120, 101, 99, 117, 116, 111, 114, 0,
];

const fn menu_name(text: &str) -> [u16; 64] {
    let bytes = text.as_bytes();
    let mut result = [0u16; 64];
    let mut i = 0;
    while i < bytes.len() && i < 63 {
        result[i] = bytes[i] as u16;
        i += 1;
    }
    result
}

static mut SHORTCUT_COMPILE: ShortcutKey = ShortcutKey {
    is_ctrl: false,
    is_alt: false,
    is_shift: true,
    key: 0x77,
};
static mut SHORTCUT_RUN: ShortcutKey = ShortcutKey {
    is_ctrl: false,
    is_alt: false,
    is_shift: true,
    key: 0x79,
};
static mut SHORTCUT_BUILD_RUN: ShortcutKey = ShortcutKey {
    is_ctrl: true,
    is_alt: false,
    is_shift: true,
    key: 0x45,
};
static mut SHORTCUT_SHOW: ShortcutKey = ShortcutKey {
    is_ctrl: false,
    is_alt: false,
    is_shift: true,
    key: 0x7B,
};
static mut SHORTCUT_CLEAR: ShortcutKey = ShortcutKey {
    is_ctrl: true,
    is_alt: false,
    is_shift: true,
    key: 0x58,
};

const fn menu_item(text: &str, command: PluginCommand, shortcut: *mut ShortcutKey) -> FuncItem {
    FuncItem {
        item_name: menu_name(text),
        func: command,
        cmd_id: 0,
        init2check: false,
        shortcut,
    }
}

static mut FUNC_ITEMS: [FuncItem; MENU_ITEM_COUNT as usize] = [
    menu_item("Compile", Some(command_compile), std::ptr::addr_of_mut!(SHORTCUT_COMPILE)),
    menu_item("Compile && Run", Some(command_build_run), std::ptr::addr_of_mut!(SHORTCUT_BUILD_RUN)),
    menu_item("Run", Some(command_run), std::ptr::addr_of_mut!(SHORTCUT_RUN)),
    menu_item("Open Java Console", Some(command_show_console), std::ptr::addr_of_mut!(SHORTCUT_SHOW)),
    menu_item("Open Settings", Some(command_open_settings), std::ptr::null_mut()),
    menu_item("Theme", Some(command_toggle_theme), std::ptr::null_mut()),
    menu_item("Clear Console", Some(command_clear_console), std::ptr::addr_of_mut!(SHORTCUT_CLEAR)),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum ThemeMode {
    Follow,
    Dark,
    Light,
}

#[derive(Clone)]
struct Settings {
    theme: ThemeMode,
    jdk_home: String,
    extra_classpath: String,
    javac_args: String,
    java_args: String,
    program_args: String,
    release: String,
    working_directory: String,
    environment: String,
    template_style: String,
    clear_console: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Follow,
            jdk_home: String::new(),
            extra_classpath: String::new(),
            javac_args: "-Xlint:all".to_owned(),
            java_args: "-Xms32m -Xmx512m".to_owned(),
            program_args: String::new(),
            release: String::new(),
            working_directory: String::new(),
            environment: String::new(),
            template_style: "compact".to_owned(),
            clear_console: true,
        }
    }
}

impl Settings {
    fn load(path: &Path) -> Self {
        let mut settings = Self::default();
        if let Ok(content) = fs::read_to_string(path) {
            for line in content.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                    continue;
                }
                let Some((key, value)) = line.split_once('=') else {
                    continue;
                };
                let value = value.trim().to_owned();
                match key.trim() {
                    "console_theme" => {
                        settings.theme = match value.to_ascii_lowercase().as_str() {
                            "dark" => ThemeMode::Dark,
                            "light" => ThemeMode::Light,
                            _ => ThemeMode::Follow,
                        };
                    }
                    "jdk_home" => settings.jdk_home = value,
                    "extra_classpath" => settings.extra_classpath = value,
                    "javac_args" => settings.javac_args = value,
                    "java_args" => settings.java_args = value,
                    "program_args" => settings.program_args = value,
                    "release" => settings.release = value,
                    "working_directory" => settings.working_directory = value,
                    "environment" => settings.environment = value,
                    "template_style" => settings.template_style = value,
                    "clear_console" => settings.clear_console = value.eq_ignore_ascii_case("true"),
                    _ => {}
                }
            }
        } else {
            let _ = write_default_settings(path);
        }
        settings
    }

    fn save(&self, path: &Path) {
        let theme = match self.theme {
            ThemeMode::Follow => "follow",
            ThemeMode::Dark => "dark",
            ThemeMode::Light => "light",
        };
        let contents = format!(
            "console_theme={theme}\njdk_home={}\nextra_classpath={}\njavac_args={}\njava_args={}\nprogram_args={}\nrelease={}\nworking_directory={}\nenvironment={}\ntemplate_style={}\nclear_console={}\n",
            self.jdk_home, self.extra_classpath, self.javac_args, self.java_args,
            self.program_args, self.release, self.working_directory, self.environment,
            self.template_style, self.clear_console
        );
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, contents);
    }
}

#[derive(Clone, Copy)]
struct ThemeColors {
    background: DWORD,
    control_background: DWORD,
    text: DWORD,
    muted_text: DWORD,
    edge: DWORD,
    success: DWORD,
    error: DWORD,
    warning: DWORD,
    accent_background: DWORD,
    accent_text: DWORD,
}

impl ThemeColors {
    fn light() -> Self {
        Self {
            background: rgb(250, 250, 252),
            control_background: rgb(255, 255, 255),
            text: rgb(31, 35, 40),
            muted_text: rgb(92, 100, 110),
            edge: rgb(218, 222, 228),
            success: rgb(22, 132, 67),
            error: rgb(196, 43, 28),
            warning: rgb(156, 104, 0),
            accent_background: rgb(232, 241, 252),
            accent_text: rgb(32, 86, 145),
        }
    }

    fn dark() -> Self {
        Self {
            background: rgb(30, 30, 30),
            control_background: rgb(37, 37, 38),
            text: rgb(220, 220, 220),
            muted_text: rgb(156, 163, 175),
            edge: rgb(67, 67, 70),
            success: rgb(110, 220, 145),
            error: rgb(255, 115, 115),
            warning: rgb(245, 190, 95),
            accent_background: rgb(43, 61, 80),
            accent_text: rgb(220, 235, 255),
        }
    }
}

#[repr(C)]
struct CHARFORMAT2W {
    cb_size: UINT,
    dw_mask: DWORD,
    dw_effects: DWORD,
    y_height: i32,
    y_offset: i32,
    cr_text_color: DWORD,
    b_char_set: BYTE,
    b_pitch_and_family: BYTE,
    sz_face_name: [u16; 32],
    w_weight: WORD,
    s_spacing: i16,
    cr_back_color: DWORD,
    lcid: DWORD,
    dw_reserved: DWORD,
    s_style: i16,
    w_kerning: WORD,
    b_underline_type: BYTE,
    b_animation: BYTE,
    b_rev_author: BYTE,
    b_reserved1: BYTE,
}

#[derive(Clone, Copy)]
enum ConsoleTone {
    Normal,
    Success,
    Error,
    Warning,
    Muted,
}

struct ConsoleChunk {
    text: String,
    tone: ConsoleTone,
    newline: bool,
}

struct AppState {
    npp: isize,
    scintilla_main: isize,
    scintilla_second: isize,
    panel: isize,
    output: isize,
    input: isize,
    status: isize,
    title: isize,
    brush: isize,
    control_brush: isize,
    console_font: isize,
    ui_font: isize,
    font_scale: i32,
    registered: bool,
    settings_path: PathBuf,
    settings: Settings,
    colors: ThemeColors,
}

impl Default for AppState {
    fn default() -> Self {
        let settings_path = settings_path();
        let settings = Settings::load(&settings_path);
        Self {
            npp: 0,
            scintilla_main: 0,
            scintilla_second: 0,
            panel: 0,
            output: 0,
            input: 0,
            status: 0,
            title: 0,
            brush: 0,
            control_brush: 0,
            console_font: 0,
            ui_font: 0,
            font_scale: 100,
            registered: false,
            settings_path,
            settings,
            colors: ThemeColors::light(),
        }
    }
}

static APP: OnceLock<Mutex<AppState>> = OnceLock::new();
static INPUT_WRITER: OnceLock<Mutex<Option<ChildStdin>>> = OnceLock::new();
static ACTIVE_PID: AtomicU32 = AtomicU32::new(0);
static TASK_RUNNING: AtomicBool = AtomicBool::new(false);
static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);
static CANCEL_REQUESTED: AtomicBool = AtomicBool::new(false);
static TASK_HANDLE: OnceLock<Mutex<Option<JoinHandle<()>>>> = OnceLock::new();
static PROCESS_LAUNCH_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static MODULE_HANDLE: AtomicIsize = AtomicIsize::new(0);

fn app() -> &'static Mutex<AppState> {
    APP.get_or_init(|| Mutex::new(AppState::default()))
}

fn input_writer() -> &'static Mutex<Option<ChildStdin>> {
    INPUT_WRITER.get_or_init(|| Mutex::new(None))
}

fn task_handle() -> &'static Mutex<Option<JoinHandle<()>>> {
    TASK_HANDLE.get_or_init(|| Mutex::new(None))
}

fn process_launch_lock() -> &'static Mutex<()> {
    PROCESS_LAUNCH_LOCK.get_or_init(|| Mutex::new(()))
}

fn settings_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("JavaExecutor").join("settings.ini")
}

fn cache_root() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("JavaExecutor").join("cache")
}

fn write_default_settings(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(
        path,
        "console_theme=follow\njdk_home=\nextra_classpath=\njavac_args=-Xlint:all\njava_args=-Xms32m -Xmx512m\nprogram_args=\nrelease=\nworking_directory=\nenvironment=\ntemplate_style=compact\nclear_console=true\n",
    )
}

fn rgb(red: u8, green: u8, blue: u8) -> DWORD {
    (red as DWORD) | ((green as DWORD) << 8) | ((blue as DWORD) << 16)
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn os_wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(std::iter::once(0)).collect()
}

#[cfg(not(windows))]
fn os_wide(value: &OsStr) -> Vec<u16> {
    wide(&value.to_string_lossy())
}

fn wide_to_string(value: &[u16]) -> String {
    let end = value.iter().position(|unit| *unit == 0).unwrap_or(value.len());
    String::from_utf16_lossy(&value[..end])
}

fn get_module_handle() -> HINSTANCE {
    let cached = MODULE_HANDLE.load(Ordering::Relaxed);
    if cached != 0 {
        return cached as HINSTANCE;
    }
    let mut module: HINSTANCE = std::ptr::null_mut();
    let address = plugin_set_info as usize as LPCWSTR;
    unsafe {
        let _ = GetModuleHandleExW(0x0000_0004 | 0x0000_0002, address, &mut module);
    }
    MODULE_HANDLE.store(module as isize, Ordering::Relaxed);
    module
}

#[no_mangle]
pub extern "system" fn setInfo(data: NppData) {
    plugin_set_info(data);
}

fn plugin_set_info(data: NppData) {
    let mut state = app().lock().unwrap_or_else(|e| e.into_inner());
    state.npp = data.npp_handle as isize;
    state.scintilla_main = data.scintilla_main as isize;
    state.scintilla_second = data.scintilla_second as isize;
    let _ = get_module_handle();
}

#[no_mangle]
pub extern "system" fn getName() -> LPCWSTR {
    PLUGIN_NAME.as_ptr()
}

#[no_mangle]
pub unsafe extern "system" fn getFuncsArray(count: *mut i32) -> *mut FuncItem {
    if !count.is_null() {
        *count = MENU_ITEM_COUNT;
    }
    std::ptr::addr_of_mut!(FUNC_ITEMS).cast::<FuncItem>()
}

#[no_mangle]
pub extern "system" fn beNotified(notification: *const NotifyHeader) {
    if notification.is_null() {
        return;
    }
    let code = unsafe { (*notification).code };
    match code {
        NPPN_DARKMODECHANGED => {
            let panel = app().lock().unwrap_or_else(|e| e.into_inner()).panel;
            if panel != 0 {
                unsafe {
                    let _ = PostMessageW(panel as HWND, WM_APP_THEME, 0, 0);
                }
            }
        }
        NPPN_SHUTDOWN => {
            SHUTTING_DOWN.store(true, Ordering::SeqCst);
            stop_active_process();
            let active = task_handle().lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(worker) = active {
                let _ = worker.join();
            }
            if let Ok(mut writer) = input_writer().lock() {
                *writer = None;
            }
            let panel = app().lock().unwrap_or_else(|e| e.into_inner()).panel;
            if panel != 0 && unsafe { IsWindow(panel as HWND) } != 0 {
                unsafe {
                    let _ = DestroyWindow(panel as HWND);
                }
            }
        }
        NPPN_READY => {}
        _ => {}
    }
}

#[no_mangle]
pub extern "system" fn messageProc(_message: UINT, _wparam: WPARAM, _lparam: LPARAM) -> LRESULT {
    1
}

#[no_mangle]
pub extern "system" fn isUnicode() -> BOOL {
    1
}

extern "system" fn command_compile() {
    start_action(Action::Compile);
}
extern "system" fn command_run() {
    start_action(Action::Run);
}
extern "system" fn command_build_run() {
    start_action(Action::BuildRun);
}
extern "system" fn command_show_console() {
    show_console();
}
extern "system" fn command_open_settings() {
    open_settings();
}
extern "system" fn command_toggle_theme() {
    toggle_theme();
}
extern "system" fn command_clear_console() {
    clear_console();
}

fn show_console() {
    let (npp, existing, registered) = {
        let state = app().lock().unwrap_or_else(|e| e.into_inner());
        (state.npp, state.panel, state.registered)
    };
    if npp == 0 {
        return;
    }

    let panel = if existing != 0 && unsafe { IsWindow(existing as HWND) } != 0 {
        existing as HWND
    } else {
        match create_console_window(npp as HWND) {
            Some(hwnd) => {
                let mut state = app().lock().unwrap_or_else(|e| e.into_inner());
                state.panel = hwnd as isize;
                hwnd
            }
            None => return,
        }
    };

    if !registered {
        let command_id = unsafe {
            let id = std::ptr::addr_of!(FUNC_ITEMS[MENU_SHOW_CONSOLE_INDEX].cmd_id).read();
            if id == 0 { MENU_SHOW_CONSOLE_INDEX as i32 } else { id }
        };
        let mut docking = DockingData {
            h_client: panel,
            psz_name: PANEL_TITLE.as_ptr(),
            dlg_id: command_id,
            u_mask: DWS_DF_CONT_BOTTOM | DWS_USEOWNDARKMODE,
            h_icon_tab: std::ptr::null_mut(),
            psz_add_info: std::ptr::null(),
            rc_float: RECT::default(),
            i_prev_cont: 0,
            psz_module_name: MODULE_NAME.as_ptr(),
        };
        let result = unsafe {
            SendMessageW(
                npp as HWND,
                NPPM_DMMREGASDCKDLG,
                0,
                &mut docking as *mut DockingData as LPARAM,
            )
        };
        let mut state = app().lock().unwrap_or_else(|e| e.into_inner());
        state.registered = result != 0;
    }

    unsafe {
        let _ = SendMessageW(npp as HWND, NPPM_DMMSHOW, 0, panel as LPARAM);
        let _ = ShowWindow(panel, SW_SHOW);
        let _ = UpdateWindow(panel);
    }
    refresh_theme(panel);
}

fn create_console_window(parent: HWND) -> Option<HWND> {
    let instance = get_module_handle();
    if instance.is_null() {
        return None;
    }
    let class = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(console_window_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: std::ptr::null_mut(),
        hCursor: std::ptr::null_mut(),
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: CLASS_NAME.as_ptr(),
    };
    unsafe {
        let _ = RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            0,
            CLASS_NAME.as_ptr(),
            PANEL_TITLE.as_ptr(),
            WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
            0,
            0,
            900,
            360,
            parent,
            std::ptr::null_mut(),
            instance,
            std::ptr::null_mut(),
        );
        if hwnd.is_null() {
            return None;
        }
        Some(hwnd)
    }
}

unsafe extern "system" fn console_window_proc(
    hwnd: HWND,
    message: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_CREATE => {
            create_controls(hwnd);
            refresh_theme(hwnd);
            layout_controls(hwnd);
            0
        }
        WM_SIZE => {
            layout_controls(hwnd);
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as u16;
            match id {
                CMD_UI_COMPILE => start_action(Action::Compile),
                CMD_UI_RUN => start_action(Action::Run),
                CMD_UI_BUILD_RUN => start_action(Action::BuildRun),
                CMD_UI_CLEAR => clear_console(),
                CMD_UI_STOP => stop_active_process(),
                CMD_UI_TEMPLATE => insert_template(),
                CMD_UI_SEND => {
                    send_console_input();
                    let input = app().lock().unwrap_or_else(|e| e.into_inner()).input as HWND;
                    if !input.is_null() { let _ = SetFocus(input); }
                }
                CMD_UI_SOURCE => open_source_page(),
                _ => {}
            }
            0
        }
        WM_DRAWITEM => {
            if lparam != 0 {
                draw_toolbar_button(lparam as *const DRAWITEMSTRUCT);
                return 1;
            }
            0
        }
        WM_APP_LOG | WM_APP_OUTPUT => {
            if lparam != 0 {
                let chunk = Box::from_raw(lparam as *mut ConsoleChunk);
                append_console_chunk(&chunk.text, chunk.tone, chunk.newline);
            }
            0
        }
        WM_APP_STATUS => {
            if lparam != 0 {
                let boxed = Box::from_raw(lparam as *mut String);
                let status_hwnd = app().lock().unwrap_or_else(|e| e.into_inner()).status;
                if status_hwnd != 0 {
                    let text = wide(&boxed);
                    let _ = SetWindowTextW(status_hwnd as HWND, text.as_ptr());
                }
            }
            0
        }
        WM_APP_THEME => {
            refresh_theme(hwnd);
            0
        }
        WM_APP_INPUT_STATE => {
            let enabled = wparam != 0;
            let (input, panel) = {
                let state = app().lock().unwrap_or_else(|e| e.into_inner());
                (state.input as HWND, state.panel as HWND)
            };
            if !input.is_null() {
                let _ = EnableWindow(input, if enabled { 1 } else { 0 });
                if enabled {
                    let length = GetWindowTextLengthW(input).max(0) as usize;
                    let _ = SendMessageW(input, EM_SETSEL, length, length as LPARAM);
                    let _ = SetFocus(input);
                }
                let _ = InvalidateRect(input, std::ptr::null(), 1);
            }
            let send = GetDlgItemSafe(panel, CMD_UI_SEND);
            if !send.is_null() {
                let _ = EnableWindow(send, if enabled { 1 } else { 0 });
                let _ = InvalidateRect(send, std::ptr::null(), 1);
            }
            0
        }
        WM_APP_ZOOM => {
            let delta = (wparam as isize) as i16;
            adjust_ui_scale(hwnd, if delta > 0 { 1 } else { -1 });
            0
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let dc = wparam as HDC;
            let control = lparam as HWND;
            let (colors, panel_brush, edit_brush, status_hwnd, input_hwnd) = {
                let state = app().lock().unwrap_or_else(|e| e.into_inner());
                (state.colors, state.brush as HBRUSH, state.control_brush as HBRUSH, state.status as HWND, state.input as HWND)
            };
            let color = if control == status_hwnd { colors.muted_text } else { colors.text };
            let is_edit = message == WM_CTLCOLOREDIT || control == input_hwnd;
            let (background, brush) = if is_edit {
                (colors.control_background, edit_brush)
            } else {
                (colors.background, panel_brush)
            };
            let _ = SetTextColor(dc, color);
            let _ = SetBkColor(dc, background);
            brush as LRESULT
        }
        WM_ERASEBKGND => {
            let (brush, width_height) = {
                let mut rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut rect);
                let state = app().lock().unwrap_or_else(|e| e.into_inner());
                (state.brush as HBRUSH, rect)
            };
            if !brush.is_null() {
                let _ = FillRect(wparam as HDC, &width_height, brush);
                1
            } else {
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
        }
        WM_DESTROY => {
            let resources = {
                let mut state = app().lock().unwrap_or_else(|e| e.into_inner());
                if state.panel == hwnd as isize {
                    let resources = (
                        state.brush as HGDIOBJ,
                        state.control_brush as HGDIOBJ,
                        state.console_font as HGDIOBJ,
                        state.ui_font as HGDIOBJ,
                    );
                    state.panel = 0;
                    state.output = 0;
                    state.input = 0;
                    state.status = 0;
                    state.title = 0;
                    state.brush = 0;
                    state.control_brush = 0;
                    state.console_font = 0;
                    state.ui_font = 0;
                    state.font_scale = 100;
                    state.registered = false;
                    Some(resources)
                } else {
                    None
                }
            };
            if let Some(resources) = resources {
                for resource in [resources.0, resources.1, resources.2, resources.3] {
                    if !resource.is_null() {
                        let _ = DeleteObject(resource);
                    }
                }
            }
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

unsafe fn create_controls(parent: HWND) {
    let instance = get_module_handle();
    let button_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW;
    let static_style = WS_CHILD | WS_VISIBLE;
    let edit_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | WS_HSCROLL
        | ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | ES_AUTOHSCROLL;
    let input_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | WS_VSCROLL
        | ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN;
    let title = create_child(parent, "STATIC", "XTHS : Run Your Java App Directly from Notepad++.", static_style, 12, 10, 260, 24, CMD_UI_TITLE, instance);
    let status = create_child(parent, "STATIC", "Ready", static_style, 280, 10, 220, 24, CMD_UI_STATUS, instance);
    let _ = create_child(parent, "BUTTON", "Compile", button_style, 12, 42, 82, 30, CMD_UI_COMPILE, instance);
    let _ = create_child(parent, "BUTTON", "Compile && Run", button_style, 100, 42, 116, 30, CMD_UI_BUILD_RUN, instance);
    let _ = create_child(parent, "BUTTON", "Run", button_style, 222, 42, 62, 30, CMD_UI_RUN, instance);
    let _ = create_child(parent, "BUTTON", "Insert Template", button_style, 290, 42, 118, 30, CMD_UI_TEMPLATE, instance);
    let _ = create_child(parent, "BUTTON", "Clear", button_style, 414, 42, 64, 30, CMD_UI_CLEAR, instance);
    let _ = create_child(parent, "BUTTON", "Stop", button_style, 484, 42, 62, 30, CMD_UI_STOP, instance);
    let _ = create_child(parent, "BUTTON", "Source", button_style, 552, 42, 76, 30, CMD_UI_SOURCE, instance);
    let library = wide("Msftedit.dll");
    let _ = LoadLibraryW(library.as_ptr());
    let output = create_child(parent, "RICHEDIT50W", "", edit_style, 12, 82, 860, 130, CMD_UI_OUTPUT, instance);
    let input = create_child(parent, "EDIT", "", input_style, 12, 220, 770, 90, CMD_UI_INPUT, instance);
    let _ = create_child(parent, "BUTTON", "Send", button_style, 790, 280, 82, 30, CMD_UI_SEND, instance);
    let console_face = wide("Cascadia Mono");
    let ui_face = wide("Segoe UI");
    let console_font = CreateFontW(-14, 0, 0, 0, FW_NORMAL, 0, 0, 0, 1, 0, 0, 5, 0x31, console_face.as_ptr());
    let ui_font = CreateFontW(-13, 0, 0, 0, FW_NORMAL, 0, 0, 0, 1, 0, 0, 5, 0x31, ui_face.as_ptr());
    {
        let mut state = app().lock().unwrap_or_else(|e| e.into_inner());
        state.title = title as isize;
        state.status = status as isize;
        state.output = output as isize;
        state.input = input as isize;
        state.console_font = console_font as isize;
        state.ui_font = ui_font as isize;
    }
    let _ = SendMessageW(output, EM_EXLIMITTEXT, 0, 4_000_000);
    let _ = SendMessageW(output, WM_SETFONT, console_font as WPARAM, 1);
    let _ = SetWindowSubclass(input, Some(console_control_subclass_proc), 2, 0);
    let _ = SetWindowSubclass(output, Some(console_control_subclass_proc), 1, 0);
    let _ = SendMessageW(input, EM_SETLIMITTEXT, 32767, 0);
    let _ = InvalidateRect(input, std::ptr::null(), 1);
    let _ = SendMessageW(input, WM_SETFONT, ui_font as WPARAM, 1);
    let _ = EnableWindow(input, 0);
    for handle in [title, status, input] {
        let _ = SendMessageW(handle, WM_SETFONT, ui_font as WPARAM, 1);
    }
    for id in [CMD_UI_COMPILE, CMD_UI_RUN, CMD_UI_BUILD_RUN, CMD_UI_CLEAR, CMD_UI_STOP, CMD_UI_TEMPLATE, CMD_UI_SEND, CMD_UI_SOURCE] {
        let control = child_by_id(parent, id);
        if !control.is_null() {
            let _ = SendMessageW(control, WM_SETFONT, ui_font as WPARAM, 1);
        }
    }
    let send = child_by_id(parent, CMD_UI_SEND);
    if !send.is_null() {
        let _ = EnableWindow(send, 0);
    }
}

unsafe fn layout_controls(parent: HWND) {
    let mut rect = RECT::default();
    let _ = GetClientRect(parent, &mut rect);
    let width = (rect.right - rect.left).max(320);
    let height = (rect.bottom - rect.top).max(160);
    let (output, input, status, title, scale) = {
        let state = app().lock().unwrap_or_else(|e| e.into_inner());
        (state.output as HWND, state.input as HWND, state.status as HWND, state.title as HWND, state.font_scale)
    };

    let status_x = (width - 160).max(200);
    let status_width = (width - status_x - 12).max(80);
    let _ = MoveWindow(title, 12, 8, (status_x - 24).max(160), 26, 1);
    let _ = MoveWindow(status, status_x, 9, status_width, 24, 1);

    let output_top = if width >= 660 {
        for (id, x, button_width) in [
            (CMD_UI_COMPILE, 12, 82),
            (CMD_UI_BUILD_RUN, 102, 116),
            (CMD_UI_RUN, 226, 62),
            (CMD_UI_TEMPLATE, 296, 118),
            (CMD_UI_CLEAR, 422, 64),
            (CMD_UI_STOP, 494, 62),
            (CMD_UI_SOURCE, 562, 76),
        ] {
            let button = child_by_id(parent, id);
            if !button.is_null() {
                let _ = MoveWindow(button, x, 42, button_width, 30, 1);
                let _ = ShowWindow(button, SW_SHOW);
            }
        }
        82
    } else {
        for (id, x, button_width) in [
            (CMD_UI_COMPILE, 12, 78),
            (CMD_UI_BUILD_RUN, 98, 120),
            (CMD_UI_RUN, 226, 60),
        ] {
            let button = child_by_id(parent, id);
            if !button.is_null() {
                let _ = MoveWindow(button, x, 40, button_width, 28, 1);
            }
        }
        for (id, x, button_width) in [
            (CMD_UI_TEMPLATE, 12, 120),
            (CMD_UI_CLEAR, 140, 65),
            (CMD_UI_STOP, 213, 62),
            (CMD_UI_SOURCE, 283, 76),
        ] {
            let button = child_by_id(parent, id);
            if !button.is_null() {
                let _ = MoveWindow(button, x, 74, button_width, 28, 1);
            }
        }
        112
    };

    let input_height = (140 * scale / 100).clamp(104, 224).min((height - output_top - 64).max(48));
    let input_y = height - input_height - 12;
    let output_height = (input_y - output_top - 10).max(40);
    let _ = MoveWindow(output, 12, output_top, width - 24, output_height, 1);
    let _ = MoveWindow(input, 12, input_y, width - 104, input_height, 1);
    let send = child_by_id(parent, CMD_UI_SEND);
    if !send.is_null() {
        let _ = MoveWindow(send, width - 84, input_y + input_height - 34, 72, 28, 1);
    }
}

unsafe fn draw_toolbar_button(item: *const DRAWITEMSTRUCT) {
    if item.is_null() {
        return;
    }
    let item = &*item;
    let (colors, disabled) = {
        let state = app().lock().unwrap_or_else(|e| e.into_inner());
        (state.colors, item.item_state & ODS_DISABLED != 0)
    };
    let mut rect = item.rc_item;
    let selected = item.item_state & ODS_SELECTED != 0;
    let primary = item.ctl_id as u16 == CMD_UI_BUILD_RUN;
    let background = if selected { colors.edge } else if primary { colors.accent_background } else { colors.control_background };
    let foreground = if disabled { colors.muted_text } else if primary { colors.accent_text } else { colors.text };
    let brush = CreateSolidBrush(background);
    let edge = CreateSolidBrush(colors.edge);
    let _ = FillRect(item.h_dc, &rect, brush);
    let _ = FrameRect(item.h_dc, &rect, edge);
    let _ = SetBkMode(item.h_dc, TRANSPARENT);
    let _ = SetTextColor(item.h_dc, foreground);
    let id = item.ctl_id as u16;
    let label = match id {
        CMD_UI_COMPILE => "Compile",
        CMD_UI_BUILD_RUN => "Compile && Run",
        CMD_UI_RUN => "Run",
        CMD_UI_TEMPLATE => "Insert Template",
        CMD_UI_CLEAR => "Clear",
        CMD_UI_STOP => "Stop",
        CMD_UI_SEND => "Send",
        CMD_UI_SOURCE => "Source",
        _ => "",
    };
    let text = wide(label);
    let _ = DrawTextW(item.h_dc, text.as_ptr(), -1, &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    if item.item_state & ODS_FOCUS != 0 {
        let mut focus_rect = rect;
        focus_rect.left += 3;
        focus_rect.right -= 3;
        focus_rect.top += 3;
        focus_rect.bottom -= 3;
        let _ = FrameRect(item.h_dc, &focus_rect, edge);
    }
    let _ = DeleteObject(brush as HGDIOBJ);
    let _ = DeleteObject(edge as HGDIOBJ);
}

unsafe fn child_by_id(parent: HWND, id: u16) -> HWND {
    const GW_CHILD: UINT = 5;
    const GW_HWNDNEXT: UINT = 2;
    let mut child = GetWindow(parent, GW_CHILD);
    while !child.is_null() {
        if GetDlgCtrlID(child) == id as i32 {
            return child;
        }
        child = GetWindow(child, GW_HWNDNEXT);
    }
    std::ptr::null_mut()
}

unsafe fn create_child(
    parent: HWND,
    class: &str,
    title: &str,
    style: DWORD,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    id: u16,
    instance: HINSTANCE,
) -> HWND {
    let class_w = wide(class);
    let title_w = wide(title);
    CreateWindowExW(
        0,
        class_w.as_ptr(),
        title_w.as_ptr(),
        style,
        x,
        y,
        width,
        height,
        parent,
        id as usize as HMENU,
        instance,
        std::ptr::null_mut(),
    )
}

fn refresh_theme(hwnd: HWND) {
    let (npp, override_mode, old_brush) = {
        let state = app().lock().unwrap_or_else(|e| e.into_inner());
        (state.npp, state.settings.theme, state.brush as HBRUSH)
    };
    let host_dark = if npp != 0 {
        unsafe { SendMessageW(npp as HWND, NPPM_ISDARKMODEENABLED, 0, 0) != 0 }
    } else {
        false
    };
    let dark = match override_mode {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::Follow => host_dark,
    };

    let mut colors = if dark { ThemeColors::dark() } else { ThemeColors::light() };
    if dark && npp != 0 {
        let mut native = NppDarkModeColors::default();
        let result = unsafe {
            SendMessageW(
                npp as HWND,
                NPPM_GETDARKMODECOLORS,
                std::mem::size_of::<NppDarkModeColors>(),
                &mut native as *mut NppDarkModeColors as LPARAM,
            )
        };
        if result != 0 {
            colors.background = native.background;
            colors.control_background = native.softer_background;
            colors.text = native.text;
            colors.muted_text = native.darker_text;
            colors.edge = native.edge;
        }
    }

    let new_brush = unsafe { CreateSolidBrush(colors.background) };
    let new_control_brush = unsafe { CreateSolidBrush(colors.control_background) };
    let old_control_brush = {
        let mut state = app().lock().unwrap_or_else(|e| e.into_inner());
        let previous = state.control_brush as HBRUSH;
        state.colors = colors;
        state.brush = new_brush as isize;
        state.control_brush = new_control_brush as isize;
        previous
    };

    if !old_brush.is_null() {
        unsafe {
            let _ = DeleteObject(old_brush as HGDIOBJ);
        }
    }
    if !old_control_brush.is_null() {
        unsafe {
            let _ = DeleteObject(old_control_brush as HGDIOBJ);
        }
    }
    if !hwnd.is_null() {
        unsafe {
            let _ = InvalidateRect(hwnd, std::ptr::null(), 1);
            let output = GetDlgItemSafe(hwnd, CMD_UI_OUTPUT);
            let input = GetDlgItemSafe(hwnd, CMD_UI_INPUT);
            let _ = SendMessageW(output, EM_SETBKGNDCOLOR, 0, colors.control_background as LPARAM);
            for id in [CMD_UI_COMPILE, CMD_UI_RUN, CMD_UI_BUILD_RUN, CMD_UI_CLEAR, CMD_UI_STOP, CMD_UI_TEMPLATE, CMD_UI_SEND, CMD_UI_SOURCE] {
                let control = GetDlgItemSafe(hwnd, id);
                if !control.is_null() { let _ = InvalidateRect(control, std::ptr::null(), 1); }
            }
            let _ = InvalidateRect(output, std::ptr::null(), 1);
            let _ = InvalidateRect(input, std::ptr::null(), 1);
        }
    }
}

unsafe fn GetDlgItemSafe(parent: HWND, id: u16) -> HWND {
    GetDlgItem(parent, id as i32)
}

unsafe extern "system" fn console_control_subclass_proc(
    hwnd: HWND,
    message: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass_id: usize,
    _reference_data: usize,
) -> LRESULT {
    let is_input = {
        let state = app().lock().unwrap_or_else(|e| e.into_inner());
        hwnd as isize == state.input
    };
    if is_input && message == WM_KEYDOWN && wparam == VK_RETURN {
        if GetKeyState(VK_SHIFT) >= 0 {
            if (lparam & (1isize << 30)) == 0 {
                send_console_input();
            }
            return 0;
        }
    }
    if is_input && message == WM_CHAR && wparam == 13 {
        if GetKeyState(VK_SHIFT) < 0 {
            return DefSubclassProc(hwnd, message, wparam, lparam);
        }
        return 0;
    }
    if message == WM_MOUSEWHEEL && GetKeyState(VK_CONTROL) < 0 {
        let delta = ((wparam >> 16) & 0xFFFF) as u16 as i16;
        let parent = GetParent(hwnd);
        if !parent.is_null() {
            let _ = PostMessageW(parent, WM_APP_ZOOM, delta as isize as WPARAM, 0);
        }
        return 0;
    }
    let result = DefSubclassProc(hwnd, message, wparam, lparam);
    result
}

fn post_input_state(panel: isize, enabled: bool) {
    if panel != 0 {
        unsafe {
            let _ = PostMessageW(panel as HWND, WM_APP_INPUT_STATE, if enabled { 1 } else { 0 }, 0);
        }
    }
}

fn open_source_page() {
    let operation = wide("open");
    let url = wide("https://github.com/its-xths");
    unsafe {
        let _ = ShellExecuteW(std::ptr::null_mut(), operation.as_ptr(), url.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
    }
}

fn adjust_ui_scale(panel: HWND, direction: i32) {
    let (scale, old_console, old_ui, output, input, title, status) = {
        let state = app().lock().unwrap_or_else(|e| e.into_inner());
        (state.font_scale, state.console_font as HFONT, state.ui_font as HFONT, state.output as HWND, state.input as HWND, state.title as HWND, state.status as HWND)
    };
    let next_scale = (scale + direction * 10).clamp(80, 180);
    if next_scale == scale {
        return;
    }
    let console_face = wide("Cascadia Mono");
    let ui_face = wide("Segoe UI");
    let next_console = unsafe { CreateFontW(-(14 * next_scale / 100), 0, 0, 0, FW_NORMAL, 0, 0, 0, 1, 0, 0, 5, 0x31, console_face.as_ptr()) };
    let next_ui = unsafe { CreateFontW(-(13 * next_scale / 100), 0, 0, 0, FW_NORMAL, 0, 0, 0, 1, 0, 0, 5, 0x31, ui_face.as_ptr()) };
    if next_console.is_null() || next_ui.is_null() {
        if !next_console.is_null() { unsafe { let _ = DeleteObject(next_console as HGDIOBJ); } }
        if !next_ui.is_null() { unsafe { let _ = DeleteObject(next_ui as HGDIOBJ); } }
        return;
    }
    let buttons = [CMD_UI_COMPILE, CMD_UI_RUN, CMD_UI_BUILD_RUN, CMD_UI_CLEAR, CMD_UI_STOP, CMD_UI_TEMPLATE, CMD_UI_SEND, CMD_UI_SOURCE];
    {
        let mut state = app().lock().unwrap_or_else(|e| e.into_inner());
        state.console_font = next_console as isize;
        state.ui_font = next_ui as isize;
        state.font_scale = next_scale;
    }
    unsafe {
        let _ = SendMessageW(output, WM_SETFONT, next_console as WPARAM, 1);
        for handle in [input, title, status] {
            if !handle.is_null() { let _ = SendMessageW(handle, WM_SETFONT, next_ui as WPARAM, 1); }
        }
        for id in buttons {
            let button = GetDlgItemSafe(panel, id);
            if !button.is_null() { let _ = SendMessageW(button, WM_SETFONT, next_ui as WPARAM, 1); }
        }
        let mut format = CHARFORMAT2W {
            cb_size: std::mem::size_of::<CHARFORMAT2W>() as UINT,
            dw_mask: CFM_SIZE,
            dw_effects: 0,
            y_height: 14 * next_scale / 100 * 20,
            y_offset: 0,
            cr_text_color: 0,
            b_char_set: 1,
            b_pitch_and_family: 0,
            sz_face_name: [0; 32],
            w_weight: 0,
            s_spacing: 0,
            cr_back_color: 0,
            lcid: 0,
            dw_reserved: 0,
            s_style: 0,
            w_kerning: 0,
            b_underline_type: 0,
            b_animation: 0,
            b_rev_author: 0,
            b_reserved1: 0,
        };
        let _ = SendMessageW(output, EM_SETCHARFORMAT, SCF_ALL, &mut format as *mut CHARFORMAT2W as LPARAM);
        layout_controls(panel);
        let _ = InvalidateRect(panel, std::ptr::null(), 1);
    }
    if !old_console.is_null() { unsafe { let _ = DeleteObject(old_console as HGDIOBJ); } }
    if !old_ui.is_null() { unsafe { let _ = DeleteObject(old_ui as HGDIOBJ); } }
}

fn append_console(text: &str) {
    append_console_chunk(text, tone_for_log(text), true);
}

fn append_console_chunk(text: &str, tone: ConsoleTone, newline: bool) {
    let output = app().lock().unwrap_or_else(|e| e.into_inner()).output;
    if output == 0 || text.is_empty() && !newline {
        return;
    }
    let mut value = text.replace("\r\n", "\n").replace('\r', "\n");
    if newline && !value.ends_with('\n') {
        value.push('\n');
    }
    value = value.replace('\n', "\r\n");
    let wide_text = wide(&value);
    let colors = app().lock().unwrap_or_else(|e| e.into_inner()).colors;
    let color = match tone {
        ConsoleTone::Normal => colors.text,
        ConsoleTone::Success => colors.success,
        ConsoleTone::Error => colors.error,
        ConsoleTone::Warning => colors.warning,
        ConsoleTone::Muted => colors.muted_text,
    };
    let mut format = CHARFORMAT2W {
        cb_size: std::mem::size_of::<CHARFORMAT2W>() as UINT,
        dw_mask: CFM_COLOR,
        dw_effects: 0,
        y_height: 0,
        y_offset: 0,
        cr_text_color: color,
        b_char_set: 1,
        b_pitch_and_family: 0,
        sz_face_name: [0; 32],
        w_weight: 0,
        s_spacing: 0,
        cr_back_color: 0,
        lcid: 0,
        dw_reserved: 0,
        s_style: 0,
        w_kerning: 0,
        b_underline_type: 0,
        b_animation: 0,
        b_rev_author: 0,
        b_reserved1: 0,
    };
    unsafe {
        let length = SendMessageW(output as HWND, WM_GETTEXTLENGTH, 0, 0).max(0) as usize;
        let _ = SendMessageW(output as HWND, EM_SETSEL, length, length as LPARAM);
        let _ = SendMessageW(output as HWND, EM_SETCHARFORMAT, SCF_SELECTION, &mut format as *mut CHARFORMAT2W as LPARAM);
        let _ = SendMessageW(output as HWND, EM_REPLACESEL, 0, wide_text.as_ptr() as LPARAM);
        let _ = SendMessageW(output as HWND, EM_SCROLLCARET, 0, 0);
    }
}

fn tone_for_log(text: &str) -> ConsoleTone {
    let lower = text.to_ascii_lowercase();
    if lower.contains("[error]") || lower.contains("[failed]") || lower.contains("[compile error]") || lower.contains("[input error]") || lower.contains("could not") {
        ConsoleTone::Error
    } else if lower.contains("[success]") || lower.contains("[done]") || lower.contains("[exit]") && lower.contains("code 0") {
        ConsoleTone::Success
    } else if lower.contains("warning:") || lower.contains("[warning]") {
        ConsoleTone::Warning
    } else if lower.starts_with("[compile]") || lower.starts_with("[run]") || lower.starts_with("[info]") || lower.starts_with("[stdin]") {
        ConsoleTone::Muted
    } else {
        ConsoleTone::Normal
    }
}

fn clear_console() {
    let output = app().lock().unwrap_or_else(|e| e.into_inner()).output;
    if output != 0 {
        unsafe {
            let empty = [0u16];
            let _ = SetWindowTextW(output as HWND, empty.as_ptr());
        }
    }
}

fn post_log(hwnd: isize, message: impl Into<String>) {
    let text = message.into();
    post_console_chunk(hwnd, text.clone(), tone_for_log(&text), true, WM_APP_LOG);
}

fn post_output(hwnd: isize, message: impl Into<String>, tone: ConsoleTone) {
    post_console_chunk(hwnd, message.into(), tone, false, WM_APP_OUTPUT);
}

fn post_console_chunk(hwnd: isize, text: String, tone: ConsoleTone, newline: bool, message: UINT) {
    let target = hwnd as HWND;
    if target.is_null() || unsafe { IsWindow(target) } == 0 {
        return;
    }
    let pointer = Box::into_raw(Box::new(ConsoleChunk { text, tone, newline }));
    let posted = unsafe { PostMessageW(target, message, 0, pointer as LPARAM) };
    if posted == 0 {
        unsafe { drop(Box::from_raw(pointer)); }
    }
}

fn post_status(hwnd: isize, message: impl Into<String>) {
    let target = hwnd as HWND;
    if target.is_null() || unsafe { IsWindow(target) } == 0 {
        return;
    }
    let boxed = Box::new(message.into());
    let pointer = Box::into_raw(boxed);
    let posted = unsafe { PostMessageW(target, WM_APP_STATUS, 0, pointer as LPARAM) };
    if posted == 0 {
        unsafe {
            drop(Box::from_raw(pointer));
        }
    }
}

fn get_console_handles() -> (isize, isize) {
    let state = app().lock().unwrap_or_else(|e| e.into_inner());
    (state.panel, state.output)
}

fn send_console_input() {
    let input = app().lock().unwrap_or_else(|e| e.into_inner()).input;
    if input == 0 || unsafe { IsWindow(input as HWND) } == 0 {
        return;
    }
    let mut buffer = vec![0u16; 32768];
    let count = unsafe { GetWindowTextW(input as HWND, buffer.as_mut_ptr(), buffer.len() as i32) };
    let text = String::from_utf16_lossy(&buffer[..count.max(0) as usize]);
    let result = input_writer()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_mut()
        .map(|writer| {
            writer.write_all(text.as_bytes())?;
            writer.write_all(b"\n")?;
            writer.flush()
        });
    match result {
        Some(Ok(())) => {
            if text.is_empty() {
                append_console("[stdin] <empty line>");
            } else {
                append_console(&format!("[stdin] {text}"));
            }
            unsafe {
                let empty = [0u16];
                let _ = SetWindowTextW(input as HWND, empty.as_ptr());
            }
        }
        Some(Err(error)) => append_console(&format!("[input error] {error}")),
        None => append_console("[info] The running Java process is not accepting input."),
    }
}

#[derive(Clone, Copy)]
enum Action {
    Compile,
    Run,
    BuildRun,
}

struct JavaTools {
    java: PathBuf,
    javac: Option<PathBuf>,
}

struct BuildContext {
    source_path: PathBuf,
    source_bytes: Vec<u8>,
    package_name: String,
    main_class: String,
    parent_dir: PathBuf,
    working_dir: PathBuf,
    source_root: PathBuf,
    cache_dir: PathBuf,
    classes_dir: PathBuf,
    class_file: PathBuf,
    java_tools: JavaTools,
    settings: Settings,
}

fn start_action(action: Action) {
    if SHUTTING_DOWN.load(Ordering::SeqCst) {
        return;
    }
    show_console();
    if TASK_RUNNING.swap(true, Ordering::SeqCst) {
        append_console("[busy] A Java task is already running. Stop it before starting another.");
        return;
    }

    CANCEL_REQUESTED.store(false, Ordering::SeqCst);
    let context = match current_build_context() {
        Ok(context) => context,
        Err(error) => {
            TASK_RUNNING.store(false, Ordering::SeqCst);
            append_console(&format!("[error] {error}"));
            post_status(get_console_handles().0, "Ready");
            return;
        }
    };
    if context.settings.clear_console { clear_console(); }
    let (panel, _) = get_console_handles();
    post_input_state(panel, false);
    append_console(&format!("Java Executor  •  {}", context.source_path.display()));
    append_console("────────────────────────────────────────────────────────────");
    post_status(panel, "Working…");

    let worker = thread::spawn(move || {
        let started = Instant::now();
        let result = match action {
            Action::Compile => compile_context(&context, panel),
            Action::Run => run_context(&context, panel),
            Action::BuildRun => {
                if compile_context(&context, panel) {
                    run_context(&context, panel)
                } else {
                    false
                }
            }
        };
        let elapsed = started.elapsed().as_millis();
        post_log(panel, if result {
            format!("\n[done] Finished in {elapsed} ms.")
        } else {
            format!("\n[failed] Task ended after {elapsed} ms.")
        });
        post_status(panel, "Ready");
        TASK_RUNNING.store(false, Ordering::SeqCst);
    });
    let previous = task_handle()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .replace(worker);
    if let Some(previous) = previous {
        let _ = previous.join();
    }
}

fn current_build_context() -> Result<BuildContext, String> {
    let settings_file = {
        let state = app().lock().unwrap_or_else(|e| e.into_inner());
        state.settings_path.clone()
    };
    let refreshed_settings = Settings::load(&settings_file);
    let (panel, theme_changed) = {
        let mut state = app().lock().unwrap_or_else(|e| e.into_inner());
        let changed = state.settings.theme != refreshed_settings.theme;
        state.settings = refreshed_settings;
        (state.panel, changed)
    };
    if theme_changed && panel != 0 { refresh_theme(panel as HWND); }
    let (npp, main, second) = {
        let state = app().lock().unwrap_or_else(|e| e.into_inner());
        (state.npp, state.scintilla_main, state.scintilla_second)
    };
    if npp == 0 {
        return Err("Notepad++ is not ready yet.".to_owned());
    }

    let mut path_buffer = vec![0u16; 32_768];
    let path_ok = unsafe {
        SendMessageW(
            npp as HWND,
            NPPM_GETFULLCURRENTPATH,
            path_buffer.len(),
            path_buffer.as_mut_ptr() as LPARAM,
        )
    };
    if path_ok == 0 {
        return Err("Save the current document as a .java file before compiling or running it.".to_owned());
    }
    let path_string = wide_to_string(&path_buffer);
    if path_string.trim().is_empty() {
        return Err("The current document has no file path. Save it with a .java extension first.".to_owned());
    }
    let source_path = PathBuf::from(path_string);
    if !source_path
        .extension()
        .map(|ext| ext.to_string_lossy().eq_ignore_ascii_case("java"))
        .unwrap_or(false)
    {
        return Err("The active document is not a .java file.".to_owned());
    }
    let parent_dir = source_path
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "Could not determine the Java source directory.".to_owned())?;

    let buffer_id = unsafe { SendMessageW(npp as HWND, NPPM_GETCURRENTBUFFERID, 0, 0) as usize };
    if buffer_id == 0 {
        return Err("Notepad++ could not identify the active document buffer.".to_owned());
    }
    let encoding = unsafe { SendMessageW(npp as HWND, NPPM_GETBUFFERENCODING, buffer_id, 0) };
    if encoding != 1 && encoding != 4 {
        return Err("Save or convert this Java document to UTF-8 (Encoding → UTF-8) before running it.".to_owned());
    }

    let mut view = -1i32;
    unsafe {
        let _ = SendMessageW(npp as HWND, NPPM_GETCURRENTSCINTILLA, 0, &mut view as *mut i32 as LPARAM);
    }
    if !(0..=1).contains(&view) {
        return Err("Notepad++ could not identify the active editor view.".to_owned());
    }
    let scintilla = if view == 1 { second } else { main };
    if scintilla == 0 {
        return Err("Could not access the active Scintilla editor.".to_owned());
    }
    let length = unsafe { SendMessageW(scintilla as HWND, SCI_GETTEXTLENGTH, 0, 0) };
    if length < 0 || length as usize > 64 * 1024 * 1024 {
        return Err("The active source buffer is too large or could not be read.".to_owned());
    }
    let mut bytes = vec![0u8; length as usize + 1];
    unsafe {
        let _ = SendMessageW(
            scintilla as HWND,
            SCI_GETTEXT,
            bytes.len(),
            bytes.as_mut_ptr() as LPARAM,
        );
    }
    bytes.truncate(length as usize);

    let source_text = String::from_utf8_lossy(&bytes);
    let package_name = extract_package(&source_text);
    if package_name.split('.').any(|part| {
        part.is_empty()
            || part == "."
            || part == ".."
            || part.chars().any(|ch| ch == '/' || ch == '\\' || ch == ':' || ch == '\0')
    }) && !package_name.is_empty()
    {
        return Err("The package declaration contains an invalid path segment.".to_owned());
    }
    let class_name = source_path
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .filter(|stem| !stem.is_empty())
        .ok_or_else(|| "Could not determine the public Java class name from the file name.".to_owned())?;
    let main_class = if package_name.is_empty() {
        class_name.clone()
    } else {
        format!("{package_name}.{class_name}")
    };

    let mut source_root = parent_dir.clone();
    for package_part in package_name.split('.').filter(|part| !part.is_empty()).rev() {
        let folder_matches = source_root
            .file_name()
            .map(|name| name.to_string_lossy().eq_ignore_ascii_case(package_part))
            .unwrap_or(false);
        if folder_matches {
            if let Some(parent) = source_root.parent() {
                source_root = parent.to_path_buf();
            }
        } else {
            break;
        }
    }

    let cache_dir = cache_root().join(format!("{:016x}", stable_path_hash(&source_path)));
    let classes_dir = cache_dir.join("classes");
    let class_file = package_name
        .split('.')
        .filter(|part| !part.is_empty())
        .fold(classes_dir.clone(), |path, part| path.join(part))
        .join(format!("{class_name}.class"));

    let settings = app().lock().unwrap_or_else(|e| e.into_inner()).settings.clone();
    let working_dir = if settings.working_directory.trim().is_empty() {
        parent_dir.clone()
    } else {
        let configured = PathBuf::from(settings.working_directory.trim());
        if configured.is_absolute() { configured } else { parent_dir.join(configured) }
    };
    if !working_dir.is_dir() {
        return Err(format!("Working directory does not exist: {}", working_dir.display()));
    }
    let java_tools = find_java_tools(&settings)?;

    Ok(BuildContext {
        source_path,
        source_bytes: bytes,
        package_name,
        main_class,
        parent_dir,
        working_dir,
        source_root,
        cache_dir,
        classes_dir,
        class_file,
        java_tools,
        settings,
    })
}

fn extract_package(source: &str) -> String {
    for line in source.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("package") {
            if !rest.chars().next().map(char::is_whitespace).unwrap_or(false) {
                continue;
            }
            if let Some((name, _)) = rest.split_once(';') {
                let name = name.trim();
                if !name.is_empty() {
                    return name.to_owned();
                }
            }
        }
    }
    String::new()
}

fn stable_path_hash(path: &Path) -> u64 {
    let text = path.to_string_lossy().to_ascii_lowercase();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

fn find_java_tools(settings: &Settings) -> Result<JavaTools, String> {
    let configured_home = settings.jdk_home.trim().to_owned();
    let mut directories = Vec::new();
    if !configured_home.is_empty() {
        directories.push(PathBuf::from(configured_home).join("bin"));
    }
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        let candidate = PathBuf::from(home).join("bin");
        if !directories.contains(&candidate) {
            directories.push(candidate);
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&path) {
            if !directories.contains(&directory) {
                directories.push(directory);
            }
        }
    }

    let mut runtime_only = None;
    for directory in directories {
        let java = directory.join("java.exe");
        if !java.is_file() {
            continue;
        }
        let javac = directory.join("javac.exe");
        if javac.is_file() {
            return Ok(JavaTools { java, javac: Some(javac) });
        }
        if runtime_only.is_none() {
            runtime_only = Some(java);
        }
    }

    if let Some(java) = runtime_only {
        return Ok(JavaTools { java, javac: None });
    }
    Err("Java was not found. Install a JDK and set JAVA_HOME or add its bin folder to PATH.".to_owned())
}

fn compile_context(context: &BuildContext, panel: isize) -> bool {
    let Some(javac) = context.java_tools.javac.as_ref() else {
        post_log(panel, "[error] javac.exe was not found. Install a JDK (not only a JRE).\n");
        return false;
    };
    let package_dir = context
        .package_name
        .split('.')
        .filter(|part| !part.is_empty())
        .fold(context.cache_dir.join("source"), |path, part| path.join(part));
    if let Err(error) = fs::create_dir_all(&package_dir) {
        post_log(panel, format!("[error] Could not create build workspace: {error}"));
        return false;
    }
    if context.classes_dir.exists() {
        if let Err(error) = fs::remove_dir_all(&context.classes_dir) {
            post_log(panel, format!("[error] Could not clear the previous build output: {error}"));
            return false;
        }
    }
    if let Err(error) = fs::create_dir_all(&context.classes_dir) {
        post_log(panel, format!("[error] Could not create classes directory: {error}"));
        return false;
    }
    let source_name = context
        .source_path
        .file_name()
        .unwrap_or_else(|| OsStr::new("Main.java"));
    let snapshot = package_dir.join(source_name);
    if let Err(error) = fs::write(&snapshot, &context.source_bytes) {
        post_log(panel, format!("[error] Could not save the editor buffer snapshot: {error}"));
        return false;
    }

    let mut classpath = vec![context.classes_dir.clone(), context.source_root.clone(), context.parent_dir.clone()];
    classpath.extend(resolve_extra_classpath(&context.settings, &context.parent_dir));
    let classpath = match std::env::join_paths(classpath) {
        Ok(value) => value,
        Err(error) => {
            post_log(panel, format!("[error] Invalid classpath entry: {error}"));
            return false;
        }
    };

    let mut args: Vec<OsString> = vec![
        OsString::from("-encoding"),
        OsString::from("UTF-8"),
        OsString::from("-d"),
        context.classes_dir.as_os_str().to_owned(),
        OsString::from("-classpath"),
        classpath,
        OsString::from("-sourcepath"),
        context.source_root.as_os_str().to_owned(),
    ];
    if !context.settings.release.trim().is_empty() {
        args.push(OsString::from("--release"));
        args.push(OsString::from(context.settings.release.trim()));
    }
    args.extend(split_arguments(&context.settings.javac_args).into_iter().map(OsString::from));
    args.push(snapshot.into_os_string());

    post_status(panel, "Compiling…");
    post_log(panel, format!("[compile] {}", javac.display()));
    let started = Instant::now();
    let result = run_process(
        javac,
        &args,
        &context.working_dir,
        false,
        panel,
        ProcessKind::Compiler,
        &context.settings.environment,
    );
    let elapsed = started.elapsed().as_millis();
    match result {
        Ok(status) if status.success() => {
            post_log(panel, format!("[success] Compilation completed in {elapsed} ms."));
            true
        }
        Ok(status) => {
            post_log(panel, format!("[compile error] javac exited with code {:?}.", status.code()));
            false
        }
        Err(error) => {
            post_log(panel, format!("[error] Could not start javac: {error}"));
            false
        }
    }
}

fn run_context(context: &BuildContext, panel: isize) -> bool {
    if !context.class_file.is_file() {
        post_log(panel, "[error] No compiled class was found. Use Compile or Compile && Run first.");
        return false;
    }
    let mut classpath = vec![context.classes_dir.clone(), context.source_root.clone(), context.parent_dir.clone()];
    classpath.extend(resolve_extra_classpath(&context.settings, &context.parent_dir));
    let classpath = match std::env::join_paths(classpath) {
        Ok(value) => value,
        Err(error) => {
            post_log(panel, format!("[error] Invalid classpath entry: {error}"));
            return false;
        }
    };

    let mut args: Vec<OsString> = split_arguments(&context.settings.java_args)
        .into_iter()
        .map(OsString::from)
        .collect();
    args.push(OsString::from("-cp"));
    args.push(classpath);
    args.push(OsString::from(context.main_class.as_str()));
    args.extend(split_arguments(&context.settings.program_args).into_iter().map(OsString::from));

    post_status(panel, "Running…");
    post_log(panel, format!("[run] {} {}", context.java_tools.java.display(), context.main_class));
    match run_process(
        &context.java_tools.java,
        &args,
        &context.working_dir,
        true,
        panel,
        ProcessKind::Runtime,
        &context.settings.environment,
    ) {
        Ok(status) if status.success() => {
            post_log(panel, format!("[exit] Java finished with code {}.", status.code().unwrap_or(0)));
            true
        }
        Ok(status) => {
            post_log(panel, format!("[error] Java finished with exit code {:?}.", status.code()));
            false
        }
        Err(error) => {
            post_log(panel, format!("[error] Could not start java: {error}"));
            false
        }
    }
}

fn run_process(
    executable: &Path,
    args: &[OsString],
    working_directory: &Path,
    accept_stdin: bool,
    panel: isize,
    process_kind: ProcessKind,
    environment: &str,
) -> std::io::Result<ExitStatus> {
    let mut command = Command::new(executable);
    command
        .args(args)
        .current_dir(working_directory)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(if accept_stdin { Stdio::piped() } else { Stdio::null() });
    for entry in environment.split(';').map(str::trim).filter(|item| !item.is_empty()) {
        if let Some((key, value)) = entry.split_once('=') {
            if !key.trim().is_empty() { command.env(key.trim(), value.trim()); }
        }
    }
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);

    let launch_guard = process_launch_lock().lock().unwrap_or_else(|e| e.into_inner());
    if SHUTTING_DOWN.load(Ordering::SeqCst) || CANCEL_REQUESTED.load(Ordering::SeqCst) {
        return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "process launch cancelled"));
    }
    let mut child = command.spawn()?;
    ACTIVE_PID.store(child.id(), Ordering::SeqCst);
    drop(launch_guard);
    if accept_stdin {
        if let Ok(mut writer) = input_writer().lock() {
            *writer = child.stdin.take();
        }
        post_input_state(panel, true);
        post_status(panel, "Running · stdin ready");
    }

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let stdout_tone = if matches!(process_kind, ProcessKind::Runtime) { ConsoleTone::Success } else { ConsoleTone::Normal };
    let stderr_thread = stderr.map(|stream| spawn_pipe_reader(stream, panel, "[stderr] ", ConsoleTone::Error, true));
    let stdout_thread = stdout.map(|stream| spawn_pipe_reader(stream, panel, "[stdout] ", stdout_tone, false));

    let status = child.wait();
    ACTIVE_PID.store(0, Ordering::SeqCst);
    if let Ok(mut writer) = input_writer().lock() {
        *writer = None;
    }
    if accept_stdin {
        post_input_state(panel, false);
    }
    if let Some(reader) = stdout_thread {
        let _ = reader.join();
    }
    if let Some(reader) = stderr_thread {
        let _ = reader.join();
    }
    status
}

#[derive(Clone, Copy)]
enum ProcessKind {
    Compiler,
    Runtime,
}

fn spawn_pipe_reader<R: Read + Send + 'static>(reader: R, panel: isize, prefix: &'static str, tone: ConsoleTone, is_stderr: bool) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut reader = reader;
        let mut buffer = [0u8; 1024];
        let mut pending = Vec::with_capacity(1024);
        let mut first = true;
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => {
                    if !pending.is_empty() {
                        let text = String::from_utf8_lossy(&pending).to_string();
                        let current_tone = if is_stderr && text.to_ascii_lowercase().contains("warning:") {
                            ConsoleTone::Warning
                        } else {
                            tone
                        };
                        let rendered = if first { format!("{prefix}{text}") } else { text };
                        post_output(panel, rendered, current_tone);
                    }
                    break;
                }
                Ok(size) => {
                    pending.extend_from_slice(&buffer[..size]);
                    let valid_length = match std::str::from_utf8(&pending) {
                        Ok(_) => pending.len(),
                        Err(error) if error.error_len().is_none() => error.valid_up_to(),
                        Err(_) => pending.len(),
                    };
                    if valid_length == 0 {
                        continue;
                    }
                    let bytes: Vec<u8> = pending.drain(..valid_length).collect();
                    let text = String::from_utf8_lossy(&bytes).to_string();
                    let current_tone = if is_stderr && text.to_ascii_lowercase().contains("warning:") {
                        ConsoleTone::Warning
                    } else {
                        tone
                    };
                    let rendered = if first { format!("{prefix}{text}") } else { text };
                    post_output(panel, rendered, current_tone);
                    first = false;
                }
                Err(error) => {
                    post_log(panel, format!("[error] Output stream could not be read: {error}"));
                    break;
                }
            }
        }
    })
}

fn resolve_extra_classpath(settings: &Settings, source_directory: &Path) -> Vec<PathBuf> {
    settings.extra_classpath.split(';').map(str::trim).filter(|item| !item.is_empty()).map(|item| {
        let path = PathBuf::from(item);
        if path.is_absolute() { path } else { source_directory.join(path) }
    }).collect()
}

fn split_arguments(input: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' if chars.peek().map(|next| *next == '\'' || *next == '"' || next.is_whitespace()).unwrap_or(false) => {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            '\'' | '"' if quote == Some(ch) => quote = None,
            '\'' | '"' if quote.is_none() => quote = Some(ch),
            c if c.is_whitespace() && quote.is_none() => {
                if !current.is_empty() {
                    result.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        result.push(current);
    }
    result
}

fn stop_active_process() {
    CANCEL_REQUESTED.store(true, Ordering::SeqCst);
    let _launch_guard = process_launch_lock().lock().unwrap_or_else(|e| e.into_inner());
    let process_id = ACTIVE_PID.load(Ordering::SeqCst);
    if process_id == 0 {
        if !SHUTTING_DOWN.load(Ordering::SeqCst) {
            append_console("[info] No Java process is currently running.");
        }
        return;
    }
    unsafe {
        let process = OpenProcess(PROCESS_TERMINATE, 0, process_id);
        if process.is_null() {
            append_console("[error] Could not open the Java process to stop it.");
            return;
        }
        let stopped = TerminateProcess(process, 1) != 0;
        let _ = CloseHandle(process);
        append_console(if stopped {
            "[stop] Termination requested."
        } else {
            "[error] Windows could not terminate the process."
        });
    }
}

fn insert_template() {
    let (settings_path, npp, main, second) = {
        let state = app().lock().unwrap_or_else(|e| e.into_inner());
        (state.settings_path.clone(), state.npp, state.scintilla_main, state.scintilla_second)
    };
    let settings = Settings::load(&settings_path);
    app().lock().unwrap_or_else(|e| e.into_inner()).settings = settings.clone();
    if npp == 0 {
        return;
    }
    let mut view = -1i32;
    unsafe {
        let _ = SendMessageW(npp as HWND, NPPM_GETCURRENTSCINTILLA, 0, &mut view as *mut i32 as LPARAM);
    }
    let editor = if view == 1 { second } else { main };
    if editor == 0 {
        append_console("[error] Could not access the active editor.");
        return;
    }
    let mut path_buffer = vec![0u16; 32_768];
    let result = unsafe { SendMessageW(npp as HWND, NPPM_GETFULLCURRENTPATH, path_buffer.len(), path_buffer.as_mut_ptr() as LPARAM) };
    let file_stem = if result != 0 {
        PathBuf::from(wide_to_string(&path_buffer)).file_stem().map(|value| value.to_string_lossy().to_string()).filter(|value| !value.is_empty()).unwrap_or_else(|| "Main".to_owned())
    } else { "Main".to_owned() };
    let template = if settings.template_style.eq_ignore_ascii_case("traditional") {
        format!(
            "import java.util.*;\nimport java.io.*;\n\npublic class {file_stem} {{\n    public static void main(String[] args) {{\n        Solution solution = new Solution();\n        solution.sol();\n    }}\n\n    static class Solution {{\n        public void sol() {{\n        }}\n    }}\n}}\n"
        )
    } else {
        "import java.util.*;\nimport java.io.*;\n\nvoid main() {\n    Solution solution = new Solution();\n    solution.sol();\n}\n\nclass Solution {\n    public void sol() {\n    }\n}\n".to_owned()
    };
    let mut bytes = template.into_bytes();
    bytes.push(0);
    let position = unsafe { SendMessageW(editor as HWND, SCI_GETCURRENTPOS, 0, 0) };
    unsafe {
        let _ = SendMessageW(editor as HWND, SCI_INSERTTEXT, position as WPARAM, bytes.as_ptr() as LPARAM);
    }
    append_console("[success] Java boilerplate inserted at the caret.");
}

fn open_settings() {
    let (path, npp) = {
        let state = app().lock().unwrap_or_else(|e| e.into_inner());
        (state.settings_path.clone(), state.npp)
    };
    if npp == 0 {
        return;
    }
    let file = os_wide(path.as_os_str());
    let opened = unsafe { SendMessageW(npp as HWND, NPPM_DOOPEN, 0, file.as_ptr() as LPARAM) };
    if opened == 0 {
        append_console(&format!("[error] Could not open settings file: {}", path.display()));
    }
}

fn toggle_theme() {
    let path = { app().lock().unwrap_or_else(|e| e.into_inner()).settings_path.clone() };
    let loaded = Settings::load(&path);
    { app().lock().unwrap_or_else(|e| e.into_inner()).settings = loaded; }
    let (panel, settings) = {
        let mut state = app().lock().unwrap_or_else(|e| e.into_inner());
        state.settings.theme = match state.settings.theme {
            ThemeMode::Follow => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Follow,
        };
        (state.panel, state.settings.clone())
    };
    settings.save(&path);
    refresh_theme(panel as HWND);
    append_console(match settings.theme {
        ThemeMode::Follow => "[theme] Following Notepad++ appearance.",
        ThemeMode::Dark => "[theme] Dark theme enabled.",
        ThemeMode::Light => "[theme] Light theme enabled.",
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argument_parser_keeps_quoted_spaces() {
        assert_eq!(
            split_arguments("--enable-preview \"hello world\" 'two words'"),
            vec!["--enable-preview", "hello world", "two words"]
        );
    }

    #[test]
    fn package_parser_reads_a_standard_package_statement() {
        assert_eq!(extract_package("package org.example.demo;\nclass Main {}"), "org.example.demo");
        assert_eq!(extract_package("class Main {}"), "");
        assert_eq!(extract_package("package\torg.example;"), "org.example");
    }

    #[test]
    fn relative_classpath_entries_use_the_source_directory() {
        let mut settings = Settings::default();
        settings.extra_classpath = "lib/example.jar;build/classes".to_owned();
        assert_eq!(
            resolve_extra_classpath(&settings, Path::new("project")),
            vec![Path::new("project/lib/example.jar").to_path_buf(), Path::new("project/build/classes").to_path_buf()]
        );
    }

    #[test]
    fn path_hash_is_stable_for_case_variants_on_windows() {
        assert_eq!(stable_path_hash(Path::new("C:\\Work\\Main.java")), stable_path_hash(Path::new("c:\\work\\main.java")));
    }
}