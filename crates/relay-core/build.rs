//! Embeds every `locales/<lang>.ftl`, so adding a language needs only its file (FR-019), and
//! fingerprints the code that parses transcripts, so a cached index made by other code is
//! parsed again.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn main() {
    locales();
    parser();
}

fn locales() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut langs: Vec<(String, String)> = fs::read_dir(&dir)
        .expect("locales/ is part of the crate")
        .map(|entry| entry.expect("readable locales/").path())
        .filter(|path| path.extension().is_some_and(|x| x == "ftl"))
        .map(|path| {
            let lang = path.file_stem().unwrap().to_string_lossy().into_owned();
            // Languages are chosen by primary tag (i18n::choose_language), so `pt-BR.ftl`
            // could never be picked.
            assert!(
                (2..=3).contains(&lang.len()) && lang.chars().all(|c| c.is_ascii_lowercase()),
                "{} must be named after a primary language tag, such as ko.ftl",
                path.display()
            );
            (lang, path.to_string_lossy().into_owned())
        })
        .collect();
    // English is the source and comes first.
    langs.sort_by_key(|(lang, _)| (lang != "en", lang.clone()));
    assert!(
        langs.first().is_some_and(|(lang, _)| lang == "en"),
        "locales/en.ftl is missing"
    );
    let mut out = String::from("&[\n");
    for (lang, path) in &langs {
        out += &format!("    ({lang:?}, include_str!({path:?})),\n");
    }
    out += "]\n";
    let target = Path::new(&env::var("OUT_DIR").unwrap()).join("locales.rs");
    fs::write(target, out).unwrap();
}

/// Every source file counts: telling which ones shape the index is not worth one stale cache.
/// Dependencies are not counted: a parsing change there is a reason to bump `INDEX_FILE`.
fn parser() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    println!("cargo:rerun-if-changed={}", src.display());
    let mut files = Vec::new();
    collect(&src, &mut files);
    files.sort();
    let mut hash: u64 = 0xcbf29ce484222325;
    for file in files {
        let name = file
            .strip_prefix(&src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        // An editor's temporary file may vanish meanwhile.
        let Ok(text) = fs::read(&file) else { continue };
        for byte in name.bytes().chain([0]).chain(text) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    let target = Path::new(&env::var("OUT_DIR").unwrap()).join("parser.rs");
    fs::write(target, format!("{hash:#018x}\n")).unwrap();
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("readable src/") {
        let path = entry.expect("readable src/").path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.push(path);
        }
    }
}
