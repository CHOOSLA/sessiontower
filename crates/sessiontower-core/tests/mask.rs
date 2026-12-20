//! SC-007: every sample secret is masked; secret-free text is unchanged byte for byte.

use sessiontower_core::mask::{MASK, Masker};
use std::fs;
use std::path::PathBuf;

fn samples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/secrets/samples")
}

#[test]
fn every_sample_is_masked() {
    let masker = Masker::new(&[]).unwrap();
    let mut seen = 0;
    for entry in fs::read_dir(samples()).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if !name.ends_with(".txt") || name.ends_with(".expected.txt") || name == "clean.txt" {
            continue;
        }
        let input = fs::read_to_string(&path).unwrap();
        let expected = fs::read_to_string(path.with_extension("expected.txt")).unwrap();
        let (out, count) = masker.mask(&input);
        assert_eq!(out, expected, "sample {name}");
        assert_eq!(
            count as usize,
            expected.matches(MASK).count(),
            "count for {name}"
        );
        seen += 1;
    }
    assert!(seen >= 10, "expected one sample per pattern, found {seen}");
}

#[test]
fn clean_text_is_unchanged() {
    let masker = Masker::new(&[]).unwrap();
    let input = fs::read_to_string(samples().join("clean.txt")).unwrap();
    let (out, count) = masker.mask(&input);
    assert_eq!(out, input);
    assert_eq!(count, 0);
}

#[test]
fn user_patterns_are_added() {
    let masker = Masker::new(&["corp-[0-9]{6}".to_string()]).unwrap();
    let (out, count) = masker.mask("ticket corp-123456 closed");
    assert_eq!(out, format!("ticket {MASK} closed"));
    assert_eq!(count, 1);
}

#[test]
fn invalid_user_pattern_is_an_error() {
    assert!(Masker::new(&["(".to_string()]).is_err());
}

#[test]
fn masking_is_idempotent() {
    let masker = Masker::new(&[]).unwrap();
    let (once, _) = masker.mask("key sk-ant-api03-FAKEfakeFAKEfake0123456789abcdef");
    let (twice, n) = masker.mask(&once);
    assert_eq!(once, twice);
    assert_eq!(n, 0);
}
