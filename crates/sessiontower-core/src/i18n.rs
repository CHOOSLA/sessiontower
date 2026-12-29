//! Fluent strings and language choice (research R16, FR-019).
//!
//! Language: `--lang`, else `ui.language` (unless `auto`), else the OS setting. The first one
//! given decides; without a translation file it is English. Matching is by primary tag
//! (`ko-KR` → `ko`). A key missing from the chosen language falls back to English on its own.

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use std::{fmt, io};
use unic_langid::LanguageIdentifier;

/// Every `locales/<lang>.ftl`, embedded by `build.rs`. English is the source and comes first.
const SHIPPED: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/locales.rs"));

pub struct I18n {
    lang: String,
    chosen: Option<FluentBundle<FluentResource>>,
    english: FluentBundle<FluentResource>,
}

impl std::fmt::Debug for I18n {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("I18n").field("lang", &self.lang).finish()
    }
}

/// Primary subtag of a tag such as `ko-KR`, `ko_KR.UTF-8` or `en`.
pub fn primary_tag(tag: &str) -> String {
    tag.split(['-', '_', '.', '@'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// A language the user chose, as opposed to `auto` (any case) or nothing.
fn given(tag: &&str) -> bool {
    let tag = primary_tag(tag.trim());
    !tag.is_empty() && tag != "auto"
}

fn translated(tag: &str) -> bool {
    let tag = primary_tag(tag.trim());
    SHIPPED.iter().any(|(lang, _)| *lang == tag)
}

/// A chosen language that has no translation file, so English is shown (for config warnings).
pub fn untranslated(tag: &str) -> bool {
    given(&tag) && !translated(tag)
}

/// Picks the language tag from the command line, else config, else the OS. The first one given
/// decides: a language without a translation file is shown in English, not in the next one, so
/// choosing German on a Korean system gives English (research R16).
pub fn choose_language(cli: Option<&str>, config: &str, os: Option<&str>) -> String {
    cli.filter(given)
        .or(Some(config).filter(given))
        .or(os)
        .filter(|tag| translated(tag))
        .map(|tag| primary_tag(tag.trim()))
        .unwrap_or_else(|| "en".to_string())
}

fn bundle(lang: &str, source: &str) -> FluentBundle<FluentResource> {
    let id: LanguageIdentifier = lang.parse().unwrap_or_default();
    let mut b = FluentBundle::new(vec![id]);
    // Bidi isolation marks would leak into terminal output and the relay message.
    b.set_use_isolating(false);
    let res = FluentResource::try_new(source.to_string()).unwrap_or_else(|(res, _)| res);
    // Duplicate keys are a translation bug caught by `cargo xtask ftl-check`, not a crash.
    let _ = b.add_resource(res);
    b
}

impl I18n {
    /// Loads the shipped strings for `lang` (a tag from [`choose_language`]).
    pub fn new(lang: &str) -> I18n {
        Self::from_sources(lang, SHIPPED)
    }

    /// Picks the language from the command line, config and OS setting.
    pub fn detect(cli: Option<&str>, config: &str) -> I18n {
        let os = sys_locale::get_locale();
        I18n::new(&choose_language(cli, config, os.as_deref()))
    }

    /// For tests: explicit sources, English first.
    pub fn from_sources(lang: &str, sources: &[(&str, &str)]) -> I18n {
        let english_src = sources
            .iter()
            .find(|(l, _)| *l == "en")
            .map(|(_, s)| *s)
            .unwrap_or("");
        let chosen = (lang != "en")
            .then(|| sources.iter().find(|(l, _)| *l == lang))
            .flatten()
            .map(|(l, s)| bundle(l, s));
        I18n {
            lang: if chosen.is_some() {
                lang.to_string()
            } else {
                "en".to_string()
            },
            chosen,
            english: bundle("en", english_src),
        }
    }

    pub fn lang(&self) -> &str {
        &self.lang
    }

    /// Advances to the next shipped language tag and returns a bundle for it.
    pub fn next_language(&self) -> I18n {
        if SHIPPED.is_empty() {
            return I18n::new("en");
        }
        let next = SHIPPED
            .iter()
            .position(|(tag, _)| *tag == self.lang)
            .map_or(0, |idx| (idx + 1) % SHIPPED.len());
        I18n::new(SHIPPED[next].0)
    }

    fn format_in(
        b: &FluentBundle<FluentResource>,
        key: &str,
        args: Option<&FluentArgs>,
    ) -> Option<String> {
        let msg = b.get_message(key)?;
        let pattern = msg.value()?;
        let mut errors = Vec::new();
        let out = b.format_pattern(pattern, args, &mut errors);
        errors.is_empty().then(|| out.into_owned())
    }

    /// The message `key` with `args`; English when the chosen language lacks it, and the key
    /// itself when English lacks it too (visible in tests, never a crash).
    pub fn t_args(&self, key: &str, args: &[(&str, FluentValue<'_>)]) -> String {
        let mut fa = FluentArgs::new();
        for (k, v) in args {
            fa.set(*k, v.clone());
        }
        let fa = (!args.is_empty()).then_some(&fa);
        self.chosen
            .as_ref()
            .and_then(|b| Self::format_in(b, key, fa))
            .or_else(|| Self::format_in(&self.english, key, fa))
            .unwrap_or_else(|| key.to_string())
    }

    pub fn t(&self, key: &str) -> String {
        self.t_args(key, &[])
    }

    /// Whether English has `key`, so callers can try a specific key before a shared one.
    pub fn has(&self, key: &str) -> bool {
        self.english.has_message(key)
    }

    /// An error's text in this language: translated when sessiontower-core raised it as a [`Text`],
    /// else as the error says (operating-system messages come in the OS language).
    pub fn error(&self, error: &io::Error) -> String {
        match error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<Text>())
        {
            Some(text) => text.render(self),
            None => error.to_string(),
        }
    }
}

/// A message key and its arguments: text that sessiontower-core makes and a front-end shows in the
/// user's language, such as config warnings and sessiontower-core's own errors. `Display` gives the
/// English text, for JSON data such as `doctor --json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub key: &'static str,
    pub args: Vec<(&'static str, String)>,
}

impl Text {
    pub fn new(key: &'static str) -> Self {
        Self {
            key,
            args: Vec::new(),
        }
    }

    pub fn arg(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.args.push((name, value.into()));
        self
    }

    pub fn render(&self, lang: &I18n) -> String {
        let args: Vec<(&str, FluentValue<'_>)> = self
            .args
            .iter()
            .map(|(name, value)| (*name, FluentValue::from(value.as_str())))
            .collect();
        lang.t_args(self.key, &args)
    }

    /// As an `io::Error`, so it travels through `io::Result` and is translated where shown.
    pub fn io(self, kind: io::ErrorKind) -> io::Error {
        io::Error::new(kind, self)
    }
}

thread_local! {
    static ENGLISH: I18n = I18n::new("en");
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&ENGLISH.with(|english| self.render(english)))
    }
}

impl std::error::Error for Text {}

/// Every key defined in a Fluent source (for `ftl-check`).
pub fn keys_of(source: &str) -> Vec<String> {
    let res = FluentResource::try_new(source.to_string()).unwrap_or_else(|(res, _)| res);
    res.entries()
        .filter_map(|e| match e {
            fluent_syntax::ast::Entry::Message(m) => Some(m.id.name.to_string()),
            _ => None,
        })
        .collect()
}

/// The shipped sources, for checks and tools.
pub fn shipped() -> &'static [(&'static str, &'static str)] {
    SHIPPED
}

/// Every shipped primary language tag in embedded order.
pub fn shipped_languages() -> Vec<&'static str> {
    SHIPPED.iter().map(|(lang, _)| *lang).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EN: &str = "hello = Hello, { $name }!\nonly-en = English only\n";
    const KO: &str = "hello = 안녕하세요, { $name }님!\n";

    #[test]
    fn primary_tags() {
        assert_eq!(primary_tag("ko-KR"), "ko");
        assert_eq!(primary_tag("ko_KR.UTF-8"), "ko");
        assert_eq!(primary_tag("EN"), "en");
    }

    #[test]
    fn language_order_is_cli_config_os_english() {
        assert_eq!(choose_language(Some("ko"), "en", Some("en-US")), "ko");
        assert_eq!(choose_language(None, "ko-KR", Some("en-US")), "ko");
        assert_eq!(choose_language(None, "auto", Some("ko_KR.UTF-8")), "ko");
        assert_eq!(choose_language(None, "auto", Some("ja-JP")), "ja");
        assert_eq!(choose_language(None, "auto", Some("zh_CN.UTF-8")), "zh");
        assert_eq!(choose_language(None, "auto", Some("es-MX")), "es");
        assert_eq!(choose_language(None, "auto", Some("fr-FR")), "en");
        assert_eq!(choose_language(Some("xx"), "auto", None), "en");
        // A chosen language without a file is English, not the OS language.
        assert_eq!(choose_language(Some("de"), "auto", Some("ko-KR")), "en");
        assert_eq!(choose_language(None, "de", Some("ko-KR")), "en");
        assert_eq!(choose_language(Some("auto"), "auto", Some("ko-KR")), "ko");
        assert_eq!(choose_language(None, "Auto", Some("ko-KR")), "ko");
        assert_eq!(choose_language(None, " ko ", Some("en-US")), "ko");
        assert!(untranslated("kr") && untranslated("de-DE"));
        assert!(!untranslated("auto") && !untranslated("") && !untranslated("KO"));
    }

    #[test]
    fn missing_keys_fall_back_to_english_one_by_one() {
        let i = I18n::from_sources("ko", &[("en", EN), ("ko", KO)]);
        assert_eq!(i.lang(), "ko");
        assert_eq!(
            i.t_args("hello", &[("name", "철수".into())]),
            "안녕하세요, 철수님!"
        );
        assert_eq!(i.t("only-en"), "English only");
        assert_eq!(i.t("nowhere"), "nowhere");
    }

    #[test]
    fn no_isolation_marks_in_output() {
        let i = I18n::from_sources("en", &[("en", EN)]);
        assert_eq!(i.t_args("hello", &[("name", "Ann".into())]), "Hello, Ann!");
    }

    #[test]
    fn keys_are_listed() {
        assert_eq!(keys_of(EN), vec!["hello", "only-en"]);
    }

    #[test]
    fn next_language_cycles_shipped_languages() {
        let langs = shipped_languages();
        assert_eq!(langs, vec!["en", "ko", "ja", "zh", "es"]);
        let mut cur = I18n::new("en");
        for expected in ["ko", "ja", "zh", "es", "en"] {
            cur = cur.next_language();
            assert_eq!(cur.lang(), expected);
        }
    }
}
