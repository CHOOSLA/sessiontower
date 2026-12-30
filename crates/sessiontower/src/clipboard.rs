//! Cross-platform clipboard delivery with zero new external crates (specs/002-relay-handoff).
//! Remote-first SSH skip on ALL OSes, Win32 3-format privacy exclusion pre-gate, bounded OSC 52
//! (`<= 74,994` raw UTF-8 bytes), `$TMUX` DCS passthrough, and non-overwriting file fallback.

use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;

/// Maximum raw UTF-8 byte length eligible for OSC 52 (`<= 99,992` Base64 bytes).
pub const OSC52_MAX_RAW_BYTES: usize = 74_994;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardMethod {
    Native,
    Osc52,
    FileFallback,
}

impl ClipboardMethod {
    #[allow(dead_code)] // Used by Phase 6 (`relay --copy --json`).
    pub fn as_str(self) -> &'static str {
        match self {
            ClipboardMethod::Native => "native",
            ClipboardMethod::Osc52 => "osc52",
            ClipboardMethod::FileFallback => "file_fallback",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardDelivery {
    Confirmed,
    BestEffort,
    SavedFile,
}

impl ClipboardDelivery {
    #[allow(dead_code)] // Used by Phase 6 (`relay --copy --json`).
    pub fn as_str(self) -> &'static str {
        match self {
            ClipboardDelivery::Confirmed => "confirmed",
            ClipboardDelivery::BestEffort => "best_effort",
            ClipboardDelivery::SavedFile => "saved_file",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyOutcome {
    pub method: ClipboardMethod,
    pub delivery: ClipboardDelivery,
    pub fallback_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyEnv {
    pub is_ssh: bool,
    pub is_tty: bool,
    pub in_tmux: bool,
    pub allow_osc52: bool,
}

impl CopyEnv {
    pub fn from_process(allow_osc52: bool) -> Self {
        let non_empty = |k: &str| std::env::var_os(k).is_some_and(|v| !v.is_empty());
        Self {
            is_ssh: non_empty("SSH_TTY") || non_empty("SSH_CONNECTION"),
            is_tty: io::stdout().is_terminal(),
            in_tmux: non_empty("TMUX"),
            allow_osc52,
        }
    }
}

pub trait ClipboardBackend {
    fn write_native(&self, text: &str) -> bool;
    fn write_osc52(&self, seq: &[u8]) -> bool;
}

pub struct SystemClipboardBackend;

impl ClipboardBackend for SystemClipboardBackend {
    fn write_native(&self, text: &str) -> bool {
        write_native_os(text)
    }

    fn write_osc52(&self, seq: &[u8]) -> bool {
        let mut out = io::stdout().lock();
        out.write_all(seq).is_ok() && out.flush().is_ok()
    }
}

/// Inline RFC 4648 standard Base64 encoder (zero extra crates).
pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Builds an OSC 52 escape sequence if `text.len() <= OSC52_MAX_RAW_BYTES`.
/// Under `$TMUX`, wraps in DCS passthrough doubling every internal ESC including trailing ST.
pub fn format_osc52(text: &str, in_tmux: bool) -> Option<Vec<u8>> {
    if text.len() > OSC52_MAX_RAW_BYTES {
        return None;
    }
    let b64 = encode_base64(text.as_bytes());
    if in_tmux {
        Some(format!("\x1bPtmux;\x1b\x1b]52;c;{b64}\x1b\x1b\\\x1b\\").into_bytes())
    } else {
        Some(format!("\x1b]52;c;{b64}\x07").into_bytes())
    }
}

/// Strips NUL characters and converts lone `\n` to `\r\n` without doubling existing `\r\n`.
pub fn normalize_win32_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev_cr = false;
    for ch in text.chars() {
        if ch == '\0' {
            prev_cr = false;
            continue;
        }
        if ch == '\n' && !prev_cr {
            out.push('\r');
        }
        out.push(ch);
        prev_cr = ch == '\r';
    }
    out
}

/// Runs the three required Win32 clipboard privacy/history exclusion formats BEFORE calling
/// `SetClipboardData(CF_UNICODETEXT, ...)`. Aborts without calling `set_text` if any fails.
pub fn run_win32_privacy_gate(
    mut set_format: impl FnMut(&'static str) -> bool,
    set_text: impl FnOnce() -> bool,
) -> bool {
    const PRIVACY_FORMATS: [&str; 3] = [
        "ExcludeClipboardContentFromMonitorProcessing",
        "CanIncludeInClipboardHistory",
        "CanUploadToCloudClipboard",
    ];
    for fmt in PRIVACY_FORMATS {
        if !set_format(fmt) {
            return false;
        }
    }
    set_text()
}

/// Executes clipboard delivery with remote-first SSH skip on ALL OSes.
pub fn copy_with_backend(
    text: &str,
    env: &CopyEnv,
    backend: &dyn ClipboardBackend,
    fallback_write: impl FnOnce() -> Option<PathBuf>,
) -> CopyOutcome {
    if !env.is_ssh && backend.write_native(text) {
        return CopyOutcome {
            method: ClipboardMethod::Native,
            delivery: ClipboardDelivery::Confirmed,
            fallback_path: None,
        };
    }
    if env.allow_osc52
        && env.is_tty
        && let Some(seq) = format_osc52(text, env.in_tmux)
        && backend.write_osc52(&seq)
    {
        return CopyOutcome {
            method: ClipboardMethod::Osc52,
            delivery: ClipboardDelivery::BestEffort,
            fallback_path: None,
        };
    }
    CopyOutcome {
        method: ClipboardMethod::FileFallback,
        delivery: ClipboardDelivery::SavedFile,
        fallback_path: fallback_write(),
    }
}

/// Attempts native clipboard when not over SSH (safe to call from a background worker thread).
pub fn try_native_clipboard(text: &str) -> bool {
    let env = CopyEnv::from_process(false);
    !env.is_ssh && write_native_os(text)
}

#[cfg(windows)]
fn write_native_os(text: &str) -> bool {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{GlobalFree, HGLOBAL, HWND};
    use windows_sys::Win32::System::Console::GetConsoleWindow;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock,
    };
    use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, HWND_MESSAGE,
    };

    struct MsgWindow(HWND);
    impl Drop for MsgWindow {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    DestroyWindow(self.0);
                }
            }
        }
    }
    struct CloseGuard;
    impl Drop for CloseGuard {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }
    struct GlobalGuard(HGLOBAL);
    impl Drop for GlobalGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    GlobalFree(self.0);
                }
            }
        }
    }

    fn alloc_global(bytes: &[u8]) -> Option<GlobalGuard> {
        let hmem = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) };
        if hmem.is_null() {
            return None;
        }
        let guard = GlobalGuard(hmem);
        let ptr = unsafe { GlobalLock(hmem) };
        if ptr.is_null() {
            return None;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.cast::<u8>(), bytes.len());
            GlobalUnlock(hmem);
        }
        Some(guard)
    }

    let mut _temp_win = None;
    let hwnd = {
        let console = unsafe { GetConsoleWindow() };
        if console.is_null() {
            let class_w: Vec<u16> = OsStr::new("STATIC")
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let w = unsafe {
                CreateWindowExW(
                    0,
                    class_w.as_ptr(),
                    std::ptr::null(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                )
            };
            if w.is_null() {
                return false;
            }
            let raw = w;
            _temp_win = Some(MsgWindow(w));
            raw
        } else {
            console
        }
    };

    let mut opened = false;
    for attempt in 0..5 {
        if unsafe { OpenClipboard(hwnd) } != 0 {
            opened = true;
            break;
        }
        if attempt < 4 {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    if !opened {
        return false;
    }
    let _close = CloseGuard;
    if unsafe { EmptyClipboard() } == 0 {
        return false;
    }

    let normalized = normalize_win32_text(text);
    let utf16: Vec<u16> = normalized
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let utf16_bytes =
        unsafe { std::slice::from_raw_parts(utf16.as_ptr().cast::<u8>(), utf16.len() * 2) };

    let ok = run_win32_privacy_gate(
        |name| {
            let wide: Vec<u16> = OsStr::new(name)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let fmt = unsafe { RegisterClipboardFormatW(wide.as_ptr()) };
            if fmt == 0 {
                return false;
            }
            let mut guard = match alloc_global(&0u32.to_ne_bytes()) {
                Some(g) => g,
                None => return false,
            };
            if unsafe { SetClipboardData(fmt, guard.0) }.is_null() {
                return false;
            }
            // OS now owns the handle; disarm GlobalFree.
            guard.0 = std::ptr::null_mut();
            true
        },
        || {
            let mut guard = match alloc_global(utf16_bytes) {
                Some(g) => g,
                None => return false,
            };
            if unsafe { SetClipboardData(u32::from(CF_UNICODETEXT), guard.0) }.is_null() {
                return false;
            }
            guard.0 = std::ptr::null_mut();
            true
        },
    );
    if !ok {
        unsafe {
            EmptyClipboard();
        }
    }
    ok
}

#[cfg(target_os = "macos")]
fn write_native_os(text: &str) -> bool {
    use std::process::{Command, Stdio};
    let Ok(mut child) = Command::new("/usr/bin/pbcopy")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take()
        && stdin.write_all(text.as_bytes()).is_err()
    {
        return false;
    }
    child.wait().is_ok_and(|s| s.success())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn write_native_os(text: &str) -> bool {
    use std::process::{Command, Stdio};
    let run_tool = |program: &str, args: &[&str]| -> bool {
        let Ok(mut child) = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        if let Some(mut stdin) = child.stdin.take()
            && stdin.write_all(text.as_bytes()).is_err()
        {
            return false;
        }
        child.wait().is_ok_and(|s| s.success())
    };
    if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
        && run_tool("wl-copy", &[])
    {
        return true;
    }
    if std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty()) {
        if run_tool("xclip", &["-selection", "clipboard"]) {
            return true;
        }
        if run_tool("xsel", &["--clipboard", "--input"]) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct MockBackend {
        native_ok: bool,
        osc_ok: bool,
        native_calls: RefCell<Vec<String>>,
        osc_calls: RefCell<Vec<Vec<u8>>>,
    }

    impl MockBackend {
        fn new(native_ok: bool, osc_ok: bool) -> Self {
            Self {
                native_ok,
                osc_ok,
                native_calls: RefCell::new(Vec::new()),
                osc_calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl ClipboardBackend for MockBackend {
        fn write_native(&self, text: &str) -> bool {
            self.native_calls.borrow_mut().push(text.to_string());
            self.native_ok
        }

        fn write_osc52(&self, seq: &[u8]) -> bool {
            self.osc_calls.borrow_mut().push(seq.to_vec());
            self.osc_ok
        }
    }

    #[test]
    fn ssh_skips_native_clipboard_on_all_oses_and_routes_to_osc52_or_file() {
        let mock = MockBackend::new(true, true);
        let env = CopyEnv {
            is_ssh: true,
            is_tty: true,
            in_tmux: false,
            allow_osc52: true,
        };
        let out = copy_with_backend("hello", &env, &mock, || None);
        assert_eq!(out.method, ClipboardMethod::Osc52);
        assert_eq!(out.delivery, ClipboardDelivery::BestEffort);
        assert!(mock.native_calls.borrow().is_empty());
        assert_eq!(mock.osc_calls.borrow().len(), 1);

        // Without OSC 52 allowed (--json / --screen-reader), SSH skips native and saves file.
        let mock2 = MockBackend::new(true, true);
        let env2 = CopyEnv {
            is_ssh: true,
            is_tty: true,
            in_tmux: false,
            allow_osc52: false,
        };
        let out2 = copy_with_backend("hello", &env2, &mock2, || {
            Some(std::path::PathBuf::from("fallback.md"))
        });
        assert_eq!(out2.method, ClipboardMethod::FileFallback);
        assert_eq!(out2.delivery, ClipboardDelivery::SavedFile);
        assert!(mock2.native_calls.borrow().is_empty());
        assert!(mock2.osc_calls.borrow().is_empty());
    }

    #[test]
    fn osc52_enforces_74994_byte_cap_and_tmux_doubles_esc() {
        let exact = "a".repeat(OSC52_MAX_RAW_BYTES);
        assert!(format_osc52(&exact, false).is_some());
        let over = "a".repeat(OSC52_MAX_RAW_BYTES + 1);
        assert!(format_osc52(&over, false).is_none());

        let plain = format_osc52("hi", false).unwrap();
        assert_eq!(plain, b"\x1b]52;c;aGk=\x07");

        let tmux = format_osc52("hi", true).unwrap();
        assert_eq!(tmux, b"\x1bPtmux;\x1b\x1b]52;c;aGk=\x1b\x1b\\\x1b\\");
    }

    #[test]
    fn win32_normalization_and_privacy_gate_abort() {
        assert_eq!(normalize_win32_text("a\nb\r\nc\0d"), "a\r\nb\r\ncd");
        let calls = RefCell::new(Vec::<&'static str>::new());
        let ok = run_win32_privacy_gate(
            |name| {
                calls.borrow_mut().push(name);
                name != "CanUploadToCloudClipboard"
            },
            || {
                calls.borrow_mut().push("SET_TEXT");
                true
            },
        );
        assert!(!ok);
        assert!(!calls.borrow().contains(&"SET_TEXT"));
    }

    #[test]
    fn base64_matches_rfc4648_vectors() {
        assert_eq!(encode_base64(b""), "");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");
        assert_eq!(encode_base64(b"foo"), "Zm9v");
        assert_eq!(encode_base64(b"foobar"), "Zm9vYmFy");
    }
}
