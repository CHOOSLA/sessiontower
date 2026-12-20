use sessiontower_core::adapters::{Adapter, ScanState};
use std::path::{Path, PathBuf};

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// The fixture gate identifies the exact record that introduced format drift.
pub fn strict_scan(reader: &dyn Adapter, path: &Path) -> Result<ScanState, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut state = ScanState::default();
    for (line, row) in bytes.split_inclusive(|b| *b == b'\n').enumerate() {
        if !row.ends_with(b"\n") {
            break;
        }
        if row.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        state.lines += 1;
        reader.scan_line(row, &mut state).map_err(|err| {
            format!(
                "{} {}, line {}: {}",
                reader.id().as_str(),
                path.display(),
                line + 1,
                err.0
            )
        })?;
    }
    Ok(state)
}
