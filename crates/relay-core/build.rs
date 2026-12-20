//! Embeds every `locales/<lang>.ftl`, so adding a language needs only its file (FR-019).

use std::{env, fs, path::Path};

fn main() {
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
