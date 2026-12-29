//! Bounded backward preview window for Stage 2 TUI chat scrolling.
//! Kept outside the `BRIEF` and `PARSER` fingerprint closures in `build.rs` so Stage 2 tweaks
//! never invalidate the persisted Stage 1 brief cache.

use std::{
    collections::{HashSet, VecDeque},
    io,
    path::Path,
};

pub const MAX_WINDOW_TURNS: usize = 300;
pub const MAX_WINDOW_BYTES: usize = 192 * 1024;
pub const MAX_WINDOW_TURN_CHARS: usize = 8_000;
pub const MAX_WINDOW_TURN_BYTES: usize = 20 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowLimits {
    pub turns: usize,
    pub total_bytes: usize,
    pub turn_chars: usize,
    pub turn_bytes: usize,
}

impl Default for WindowLimits {
    fn default() -> Self {
        Self {
            turns: MAX_WINDOW_TURNS,
            total_bytes: MAX_WINDOW_BYTES,
            turn_chars: MAX_WINDOW_TURN_CHARS,
            turn_bytes: MAX_WINDOW_TURN_BYTES,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    pub turns: Vec<crate::model::Turn>,
    pub truncated_older: bool,
    pub transcript_bytes: u64,
    pub bytes_read: u64,
}

/// Reads the latest bounded window of cleaned turns in forward order.
pub fn read_window(
    agent: crate::model::AgentId,
    path: &Path,
    limits: WindowLimits,
    mask: Option<&crate::mask::Masker>,
) -> io::Result<Window> {
    let mut lines = crate::brief::ReverseLines::open(path)?;
    let size = lines.start;
    let adapter = crate::adapters::adapter(agent);
    let mut turns: Vec<crate::model::Turn> = Vec::new();
    let mut previous: Option<(crate::model::Role, String)> = None;
    let mut raw = Vec::new();
    let mut skip_identical = false;
    let mut keys = HashSet::new();
    let mut prefix_end = 0u64;
    let mut replay = false;
    let mut truncated_older = false;
    let mut total_bytes = 0usize;

    if limits.turns > 0 {
        'records: while let Some((offset, line)) = lines.next_line()? {
            if (skip_identical && raw == line) || line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            raw = line;
            skip_identical = false;
            let Ok(record) = adapter.turn_record(&raw) else {
                continue;
            };
            skip_identical = record.key.is_some() || record.turns.len() <= 1;
            let mut record_key = record.key;
            let mut inserted_key = false;
            if let Some(ref key) = record_key
                && keys.contains(key)
            {
                replay = true;
                break;
            }
            for mut turn in record.turns.into_iter().rev() {
                if turn.text.trim().is_empty() {
                    continue;
                }
                if previous.as_ref().is_some_and(|(role, text)| {
                    *role == turn.role && crate::adapters::same_turn_text(*role, text, &turn.text)
                }) {
                    let last = turns.last_mut().expect("previous turn was collected");
                    last.at = turn.at;
                    if turn.role == crate::model::Role::Tool {
                        let clipped = clip_turn(turn.role, &turn.text, limits, mask);
                        total_bytes = total_bytes
                            .saturating_sub(last.text.len())
                            .saturating_add(clipped.len());
                        last.text = clipped;
                        previous = Some((turn.role, turn.text));
                    }
                    if !inserted_key {
                        if let Some(key) = record_key.take() {
                            keys.insert(key);
                        }
                        inserted_key = true;
                    }
                    continue;
                }
                let text = std::mem::take(&mut turn.text);
                let clipped = clip_turn(turn.role, &text, limits, mask);
                let would_exceed_turns = turns.len() >= limits.turns;
                let would_exceed_bytes = !turns.is_empty()
                    && total_bytes.saturating_add(clipped.len()) > limits.total_bytes;
                if would_exceed_turns || would_exceed_bytes {
                    truncated_older = true;
                    prefix_end = offset;
                    break 'records;
                }
                total_bytes = total_bytes.saturating_add(clipped.len());
                turn.text = clipped;
                previous = Some((turn.role, text));
                turns.push(turn);
                if !inserted_key {
                    if let Some(key) = record_key.take() {
                        keys.insert(key);
                    }
                    inserted_key = true;
                }
            }
        }
    }

    let mut bytes_read = size - lines.start;
    if !replay && prefix_end > 0 && !keys.is_empty() {
        let (found, checked) =
            crate::brief::prefix_replays(&mut lines.file, prefix_end, adapter, &keys)?;
        bytes_read = bytes_read.saturating_add(checked);
        replay = found;
    }

    if replay {
        let mut latest: VecDeque<crate::model::Turn> = VecDeque::new();
        let mut window_bytes = 0usize;
        truncated_older = false;
        adapter.visit_turns(path, &mut |mut turn| {
            if limits.turns == 0 {
                truncated_older = true;
                return;
            }
            turn.text = clip_turn(turn.role, &turn.text, limits, mask);
            window_bytes = window_bytes.saturating_add(turn.text.len());
            latest.push_back(turn);
            while latest.len() > limits.turns
                || (latest.len() > 1 && window_bytes > limits.total_bytes)
            {
                if let Some(dropped) = latest.pop_front() {
                    window_bytes = window_bytes.saturating_sub(dropped.text.len());
                    truncated_older = true;
                }
            }
        })?;
        turns = latest.into();
        bytes_read = bytes_read.saturating_add(size);
    } else {
        turns.reverse();
    }

    Ok(Window {
        turns,
        truncated_older,
        transcript_bytes: size,
        bytes_read,
    })
}

fn clip_turn(
    role: crate::model::Role,
    text: &str,
    limits: WindowLimits,
    mask: Option<&crate::mask::Masker>,
) -> String {
    let char_limit = if role == crate::model::Role::Tool {
        crate::adapters::TOOL_LINE_MAX
    } else {
        limits.turn_chars
    };
    let masked = mask.map(|m| m.mask(text).0);
    let source = masked.as_deref().unwrap_or(text);
    let by_chars = match source.char_indices().nth(char_limit) {
        Some((end, _)) => &source[..end],
        None => source,
    };
    let end = floor_char_boundary(by_chars, limits.turn_bytes);
    by_chars[..end].to_owned()
}

fn floor_char_boundary(s: &str, max_bytes: usize) -> usize {
    if max_bytes >= s.len() {
        return s.len();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    end
}
