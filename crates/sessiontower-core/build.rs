//! Embeds every `locales/<lang>.ftl`, so adding a language needs only its file (FR-019), and
//! fingerprints the code that parses transcripts and makes briefs, so a cache made by other
//! code is made again.

use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
};

fn main() {
    locales();
    fingerprints();
}

/// Read when the script runs: `env!` would keep the folder it was compiled in, and cargo reuses
/// the compiled script after the checkout is moved.
fn crate_dir() -> PathBuf {
    PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"))
}

fn locales() {
    let dir = crate_dir().join("locales");
    // Absolute, like the paths `locales.rs` includes: after a move the old path is gone, so the
    // script runs again and writes the new ones. Watch every `.ftl` file too because in-place
    // edits do not always bump the parent directory's mtime.
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut langs: Vec<(String, String)> = fs::read_dir(&dir)
        .expect("locales/ is part of the crate")
        .map(|entry| entry.expect("readable locales/").path())
        .filter(|path| path.extension().is_some_and(|x| x == "ftl"))
        .map(|path| {
            println!("cargo:rerun-if-changed={}", path.display());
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
    // English comes first, followed by the promised shipped locales in cycle order.
    langs.sort_by_key(|(lang, _)| {
        let rank = match lang.as_str() {
            "en" => 0,
            "ko" => 1,
            "ja" => 2,
            "zh" => 3,
            "es" => 4,
            _ => 5,
        };
        (rank, lang.clone())
    });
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

/// A module is `src/<name>.rs` or everything under `src/<name>/`; its files are paths relative
/// to `src` with their bytes.
type Modules = BTreeMap<String, Vec<(String, Vec<u8>)>>;

/// Each fingerprint: the file it is written to under `OUT_DIR` and the modules it starts from.
const CLOSURES: [(&str, &[&str]); 2] = [("parser", &["adapters", "index"]), ("brief", &["brief"])];

/// The index is keyed by the code that parses transcripts, and the brief cache by the code that
/// makes briefs, so a cache made by other code is made again. Only those modules and lib.rs
/// count: a release that changes neither keeps the cache, which on a large store saves a
/// minute's parse. Dependencies are not counted: a parsing change there is a reason to bump
/// `INDEX_FILE`.
///
/// With `SESSIONTOWER_CORE_CLOSURE=<name>` the modules outside that closure are left out of the
/// build (lib.rs), so `cargo check` fails if closure code reaches them in a way `mentions` does
/// not see, such as `use crate::text as t` or a method defined in another module. CI checks both.
fn fingerprints() {
    let src = crate_dir().join("src");
    println!("cargo:rerun-if-changed={}", src.display());
    println!("cargo:rerun-if-changed={}", src.join("lib.rs").display());
    emit_rerun_for_tree(&src);
    println!("cargo:rerun-if-env-changed=SESSIONTOWER_CORE_CLOSURE");
    let modules = modules(&src);
    let lib = fs::read(src.join("lib.rs")).expect("readable src/lib.rs");
    let names: Vec<String> = modules.keys().map(|name| format!("{name:?}")).collect();
    println!(
        "cargo::rustc-check-cfg=cfg(outside_closure, values({}))",
        names.join(", ")
    );
    let check = env::var("SESSIONTOWER_CORE_CLOSURE").ok();
    let out = Path::new(&env::var("OUT_DIR").unwrap()).to_path_buf();
    for (name, roots) in CLOSURES {
        let closure = closure(&modules, roots);
        if check.as_deref() == Some(name) {
            for module in modules
                .keys()
                .filter(|module| !closure.contains(module.as_str()))
            {
                println!("cargo::rustc-cfg=outside_closure={module:?}");
            }
        }
        let hash = fingerprint(&modules, &closure, &lib);
        fs::write(out.join(format!("{name}.rs")), format!("{hash:#018x}\n")).unwrap();
    }
    if let Some(check) = check {
        assert!(
            CLOSURES.iter().any(|(name, _)| *name == check),
            "SESSIONTOWER_CORE_CLOSURE must name one of the fingerprints: parser, brief"
        );
    }
}

fn modules(src: &Path) -> Modules {
    let mut modules = Modules::new();
    for entry in fs::read_dir(src).expect("readable src/") {
        let path = entry.expect("readable src/").path();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let mut files = Vec::new();
        if path.is_dir() {
            collect(&path, &mut files);
        } else if path.extension().is_some_and(|x| x == "rs") && name != "lib" {
            files.push(path);
        } else {
            continue;
        }
        let files: Vec<_> = files
            .into_iter()
            // An editor's temporary file may vanish meanwhile.
            .filter_map(|file| {
                let text = fs::read(&file).ok()?;
                let name = file.strip_prefix(src).unwrap().to_string_lossy();
                Some((name.replace('\\', "/"), text))
            })
            .collect();
        // `src/foo.rs` and `src/foo/` are one module.
        modules.entry(name).or_default().extend(files);
    }
    for files in modules.values_mut() {
        files.sort();
    }
    modules
}

/// The roots and every module they mention, transitively. A module is mentioned by `<name>::`,
/// as in `crate::model::Session` and `use crate::{model::Session}`; a mention that is not a
/// path into this crate only adds a module, which costs a needless parse, never a stale cache.
/// Other uses are caught by the `SESSIONTOWER_CORE_CLOSURE` build.
fn closure<'a>(modules: &'a Modules, roots: &[&'a str]) -> BTreeSet<&'a str> {
    let mut todo: Vec<&str> = roots.to_vec();
    let mut seen = BTreeSet::new();
    while let Some(name) = todo.pop() {
        let files = modules
            .get(name)
            .unwrap_or_else(|| panic!("src/ has no module {name}"));
        if !seen.insert(name) {
            continue;
        }
        for other in modules.keys() {
            if !seen.contains(other.as_str()) && files.iter().any(|(_, text)| mentions(text, other))
            {
                todo.push(other);
            }
        }
    }
    seen
}

/// lib.rs counts in every closure: re-exports and macros there are used without a module path.
fn fingerprint(modules: &Modules, closure: &BTreeSet<&str>, lib: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    let files = closure.iter().flat_map(|name| &modules[*name]);
    for (path, text) in std::iter::once(&("lib.rs".to_string(), lib.to_vec())).chain(files) {
        for byte in path.bytes().chain([0]).chain(text.iter().copied()) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    hash
}

fn mentions(text: &[u8], module: &str) -> bool {
    let needle = format!("{module}::");
    let needle = needle.as_bytes();
    text.windows(needle.len()).enumerate().any(|(at, window)| {
        window == needle
            && (at == 0 || !(text[at - 1].is_ascii_alphanumeric() || text[at - 1] == b'_'))
    })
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

fn emit_rerun_for_tree(dir: &Path) {
    for entry in fs::read_dir(dir).expect("readable src/") {
        let path = entry.expect("readable src/").path();
        if path.is_dir() {
            println!("cargo:rerun-if-changed={}", path.display());
            emit_rerun_for_tree(&path);
        } else if path.extension().is_some_and(|x| x == "rs") {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
}
