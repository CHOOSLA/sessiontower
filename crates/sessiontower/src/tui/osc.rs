//! Asks the terminal for its background colour (OSC 11) once, after the first frame, before
//! the event loop reads input (research R17). A Device Attributes request follows it: every
//! terminal answers that one, so a terminal that ignores OSC 11 is known at once instead of
//! after the timeout, and both answers are taken off the input before the list reads keys.
//!
//! Input already waiting when the list opens skips the query, so nothing typed is mixed with
//! the answers. Characters typed while the answers are awaited are handed back to the list. An
//! answer later than the wait reaches crossterm, which reads it as Alt+`]`, characters and
//! Alt+`\`; [`LateReply`] drops those keys.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use sessiontower_core::model::Rgb;
use std::io::{self, Write};
use std::time::{Duration, Instant};

const QUERY: &[u8] = b"\x1b]11;?\x1b\\\x1b[c";

/// What the terminal said.
#[derive(Debug, Default, PartialEq)]
pub struct Reply {
    /// The Device Attributes answer arrived, so any OSC 11 answer came before it.
    pub answered: bool,
    pub background: Option<Rgb>,
    /// Printable characters typed while waiting, in order.
    pub typed: String,
}

/// Sends the query and waits up to `wait` for the answers. None when the query was not sent:
/// input was already waiting, or standard input is not a terminal.
pub fn query(wait: Duration) -> Option<Reply> {
    if input_pending()? {
        return None;
    }
    // Enable virtual-terminal input before writing the query so fast terminals and ConPTY
    // cannot deliver the reply while the console is still in pre-VT input mode.
    let _vt_guard = prepare_vt_input()?;
    let mut out = io::stdout();
    out.write_all(QUERY).ok()?;
    out.flush().ok()?;
    Some(split(&read_reply(wait)))
}

/// Takes the two answers out of `bytes`; other escape sequences and control characters are
/// dropped and the printable characters left over are what the user typed.
pub fn split(bytes: &[u8]) -> Reply {
    let text = String::from_utf8_lossy(bytes);
    let mut reply = Reply::default();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            if !c.is_control() {
                reply.typed.push(c);
            }
            continue;
        }
        match chars.next() {
            Some(']') => {
                let mut body = String::new();
                while let Some(c) = chars.next() {
                    if c == '\x07' {
                        break;
                    }
                    if c == '\x1b' {
                        chars.next_if_eq(&'\\');
                        break;
                    }
                    body.push(c);
                }
                if let Some(rgb) = parse_body(&body) {
                    reply.background = Some(rgb);
                }
            }
            Some('[') => {
                let mut params = String::new();
                for c in chars.by_ref() {
                    if ('\x40'..='\x7e').contains(&c) {
                        if c == 'c' && params.starts_with('?') {
                            reply.answered = true;
                        }
                        break;
                    }
                    params.push(c);
                }
            }
            Some('O') => {
                chars.next();
            }
            _ => {}
        }
    }
    reply
}

/// Drops the keys crossterm makes of an OSC answer that came after the wait: Alt+`]` opens it,
/// Alt+`\` (ST) or Ctrl+G (BEL) closes it. Only armed when the wait ended without an answer,
/// expires after 5 s or 64 swallowed keys, and never swallows Ctrl+C.
#[derive(Debug, Default)]
pub struct LateReply {
    armed_at: Option<Instant>,
    inside: bool,
    swallowed: usize,
}

impl LateReply {
    const TIMEOUT: Duration = Duration::from_secs(5);
    const MAX_SWALLOWED: usize = 64;

    pub fn arm(&mut self) {
        self.armed_at = Some(Instant::now());
        self.inside = false;
        self.swallowed = 0;
    }

    /// True when `key` belongs to a late answer.
    pub fn swallow(&mut self, key: &KeyEvent) -> bool {
        let Some(armed_at) = self.armed_at else {
            return false;
        };
        if armed_at.elapsed() >= Self::TIMEOUT {
            self.armed_at = None;
            self.inside = false;
            self.swallowed = 0;
            return false;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.armed_at = None;
            self.inside = false;
            self.swallowed = 0;
            return false;
        }
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        if !self.inside {
            if alt && key.code == KeyCode::Char(']') {
                self.inside = true;
                self.swallowed = 1;
                return true;
            }
            return false;
        }
        self.swallowed += 1;
        let ctrl_g =
            key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('g');
        if ctrl_g
            || (alt && key.code == KeyCode::Char('\\'))
            || self.swallowed >= Self::MAX_SWALLOWED
        {
            self.inside = false;
            self.armed_at = None;
            self.swallowed = 0;
        }
        true
    }
}

/// True once the Device Attributes answer (`ESC [ ? … c`) has arrived.
fn complete(bytes: &[u8]) -> bool {
    let Some(start) = bytes.windows(3).position(|w| w == b"\x1b[?") else {
        return false;
    };
    bytes[start..].contains(&b'c')
}

/// The text between `ESC ]` and its BEL or ST terminator: `11;rgb:RRRR/GGGG/BBBB`, components
/// of 1–4 hex digits.
fn parse_body(body: &str) -> Option<Rgb> {
    let spec = body.strip_prefix("11;")?;
    let spec = spec
        .strip_prefix("rgb:")
        .or_else(|| spec.strip_prefix("rgba:"))?;
    let mut parts = spec.split('/').map(|p| {
        let digits = p.len();
        if !(1..=4).contains(&digits) {
            return None;
        }
        let value = u32::from_str_radix(p, 16).ok()?;
        let max = (1u32 << (4 * digits)) - 1;
        Some(((value * 255 + max / 2) / max) as u8)
    });
    let r = parts.next()??;
    let g = parts.next()??;
    let b = parts.next()??;
    Some(Rgb(r, g, b))
}

#[cfg(unix)]
struct VtInputGuard;

#[cfg(unix)]
fn prepare_vt_input() -> Option<VtInputGuard> {
    Some(VtInputGuard)
}

#[cfg(unix)]
fn input_pending() -> Option<bool> {
    use std::os::fd::AsRawFd;
    let fd = io::stdin().as_raw_fd();
    let mut poll = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one valid pollfd for the duration of the call.
    let ready = unsafe { libc::poll(&mut poll, 1, 0) };
    if ready < 0 || poll.revents & (libc::POLLNVAL | libc::POLLERR | libc::POLLHUP) != 0 {
        return None;
    }
    Some(ready > 0)
}

#[cfg(unix)]
fn read_reply(wait: Duration) -> Vec<u8> {
    use std::os::fd::AsRawFd;
    let fd = io::stdin().as_raw_fd();
    let deadline = Instant::now() + wait;
    let mut reply = Vec::new();
    while !complete(&reply) {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        let mut poll = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one valid pollfd for the duration of the call.
        let ready = unsafe { libc::poll(&mut poll, 1, left.as_millis().max(1) as libc::c_int) };
        if ready < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
            continue;
        }
        if ready <= 0 || poll.revents & libc::POLLIN == 0 {
            break;
        }
        let mut buf = [0u8; 256];
        // SAFETY: reads into a local buffer of the given length.
        let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
        if n <= 0 {
            break;
        }
        reply.extend_from_slice(&buf[..n as usize]);
    }
    reply
}

#[cfg(windows)]
struct VtInputGuard {
    input: windows_sys::Win32::Foundation::HANDLE,
    previous_mode: u32,
}

#[cfg(windows)]
impl Drop for VtInputGuard {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Console::SetConsoleMode;
        // SAFETY: restores the console mode captured for this process's standard input handle.
        unsafe {
            SetConsoleMode(self.input, self.previous_mode);
        }
    }
}

#[cfg(windows)]
fn prepare_vt_input() -> Option<VtInputGuard> {
    use windows_sys::Win32::System::Console::{
        ENABLE_VIRTUAL_TERMINAL_INPUT, GetConsoleMode, GetStdHandle, STD_INPUT_HANDLE,
        SetConsoleMode,
    };
    // SAFETY: plain console calls on this process's standard input handle; Drop restores the
    // previous mode.
    unsafe {
        let input = GetStdHandle(STD_INPUT_HANDLE);
        let mut previous_mode = 0;
        if GetConsoleMode(input, &mut previous_mode) == 0 {
            return None;
        }
        // Answers arrive as key events only with virtual-terminal input on.
        if SetConsoleMode(input, previous_mode | ENABLE_VIRTUAL_TERMINAL_INPUT) == 0 {
            return None;
        }
        Some(VtInputGuard {
            input,
            previous_mode,
        })
    }
}

#[cfg(windows)]
fn input_pending() -> Option<bool> {
    use windows_sys::Win32::System::Console::{
        GetConsoleMode, GetStdHandle, INPUT_RECORD, KEY_EVENT, PeekConsoleInputW, STD_INPUT_HANDLE,
    };
    // SAFETY: reads, without removing, this process's pending console input records.
    unsafe {
        let input = GetStdHandle(STD_INPUT_HANDLE);
        let mut mode = 0;
        if GetConsoleMode(input, &mut mode) == 0 {
            return None;
        }
        let mut records: [INPUT_RECORD; 64] = std::mem::zeroed();
        let mut read = 0;
        if PeekConsoleInputW(input, records.as_mut_ptr(), records.len() as u32, &mut read) == 0 {
            return None;
        }
        // Focus and size records are always there at start; only a pressed key counts.
        Some(
            records[..read as usize]
                .iter()
                .any(|r| u32::from(r.EventType) == KEY_EVENT && r.Event.KeyEvent.bKeyDown != 0),
        )
    }
}

#[cfg(windows)]
fn read_reply(wait: Duration) -> Vec<u8> {
    use windows_sys::Win32::System::Console::{
        GetStdHandle, INPUT_RECORD, KEY_EVENT, ReadConsoleInputW, STD_INPUT_HANDLE,
    };
    use windows_sys::Win32::System::Threading::WaitForSingleObject;
    // SAFETY: plain console calls on this process's standard input handle; VtInputGuard already
    // enabled ENABLE_VIRTUAL_TERMINAL_INPUT and restores it on drop.
    unsafe {
        let input = GetStdHandle(STD_INPUT_HANDLE);
        let deadline = Instant::now() + wait;
        let mut units: Vec<u16> = Vec::new();
        loop {
            let reply = String::from_utf16_lossy(&units);
            if complete(reply.as_bytes()) {
                break;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || WaitForSingleObject(input, left.as_millis().max(1) as u32) != 0 {
                break;
            }
            let mut records: [INPUT_RECORD; 64] = std::mem::zeroed();
            let mut read = 0;
            if ReadConsoleInputW(input, records.as_mut_ptr(), records.len() as u32, &mut read) == 0
            {
                break;
            }
            // Other records (size, focus, mouse) are dropped; the list redraws after the query.
            for record in &records[..read as usize] {
                if u32::from(record.EventType) == KEY_EVENT {
                    let key = record.Event.KeyEvent;
                    let unit = key.uChar.UnicodeChar;
                    if key.bKeyDown != 0 && unit != 0 {
                        units.push(unit);
                    }
                }
            }
        }
        String::from_utf16_lossy(&units).into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(bytes: &[u8]) -> Option<Rgb> {
        split(bytes).background
    }

    #[test]
    fn replies_in_every_common_form() {
        assert_eq!(
            parse(b"\x1b]11;rgb:2828/2c2c/3434\x1b\\\x1b[?62;22c"),
            Some(Rgb(0x28, 0x2c, 0x34))
        );
        assert_eq!(parse(b"\x1b]11;rgb:ff/ff/ff\x07"), Some(Rgb(255, 255, 255)));
        assert_eq!(parse(b"\x1b]11;rgb:f/0/8\x07"), Some(Rgb(255, 0, 136)));
        assert_eq!(
            parse(b"\x1b]11;rgba:0000/0000/0000/ffff\x07"),
            Some(Rgb(0, 0, 0))
        );
        assert_eq!(
            parse(b"\x1b[?1;2c"),
            None,
            "only device attributes: no OSC 11 support"
        );
        assert_eq!(parse(b"\x1b]11;rgb:zz/00/00\x07"), None);
        assert!(complete(b"\x1b]11;rgb:0/0/0\x07\x1b[?1;2c"));
        assert!(!complete(b"\x1b]11;rgb:0/0/0\x07"));
    }

    #[test]
    fn typed_characters_are_kept_apart_from_the_answers() {
        let reply = split("lo\x1b]11;rgb:ffff/ffff/ffff\x1b\\gin\x1b[A로\x1b[?62;22c".as_bytes());
        assert_eq!(
            reply,
            Reply {
                answered: true,
                background: Some(Rgb(255, 255, 255)),
                typed: "login로".into(),
            }
        );
        let silent = split(b"ab");
        assert!(!silent.answered && silent.background.is_none());
        assert_eq!(silent.typed, "ab");
    }

    #[test]
    fn a_late_answer_is_swallowed_once() {
        let key = |c, m| KeyEvent::new(KeyCode::Char(c), m);
        let mut late = LateReply::default();
        assert!(!late.swallow(&key(']', KeyModifiers::ALT)), "not armed");
        late.arm();
        assert!(!late.swallow(&key('a', KeyModifiers::NONE)));
        assert!(late.swallow(&key(']', KeyModifiers::ALT)));
        for c in "11;rgb:0/0/0".chars() {
            assert!(late.swallow(&key(c, KeyModifiers::NONE)));
        }
        assert!(late.swallow(&key('\\', KeyModifiers::ALT)));
        assert!(
            !late.swallow(&key(']', KeyModifiers::ALT)),
            "disarmed after one answer"
        );

        // Ctrl+C is never swallowed, even inside a late reply.
        late.arm();
        assert!(late.swallow(&key(']', KeyModifiers::ALT)));
        assert!(!late.swallow(&key('c', KeyModifiers::CONTROL)));

        // Unterminated replies disarm after 64 swallowed keys.
        late.arm();
        assert!(late.swallow(&key(']', KeyModifiers::ALT)));
        for _ in 0..63 {
            assert!(late.swallow(&key('x', KeyModifiers::NONE)));
        }
        assert!(!late.swallow(&key('x', KeyModifiers::NONE)));

        // Armed state expires after 5 s.
        late.arm();
        late.armed_at = Some(Instant::now() - Duration::from_secs(6));
        assert!(!late.swallow(&key(']', KeyModifiers::ALT)));
    }
}
