//! Optional config file, agent homes and skill folders, cache and state locations
//! (contracts/config.md, contracts/keys.md, data-model.md `AgentSpec`).
//!
//! The environment is passed in as an [`Env`] value so tests never touch process variables.
//! A bad config never stops the tool: problems become `warnings`, reported by `doctor`.

use crate::i18n::Text;
use crate::model::{AgentId, AgentSpec, Rgb};
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------- environment ---

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    MacOs,
    Linux,
}

impl Os {
    pub fn current() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::MacOs
        } else {
            Os::Linux
        }
    }
}

/// A snapshot of what the tool reads from its environment.
#[derive(Debug, Clone)]
pub struct Env {
    vars: HashMap<String, String>,
    pub home: PathBuf,
    pub os: Os,
}

impl Env {
    pub fn new(home: impl Into<PathBuf>, os: Os) -> Env {
        Env {
            vars: HashMap::new(),
            home: home.into(),
            os,
        }
    }

    pub fn from_process() -> Env {
        let home = directories::BaseDirs::new()
            .map(|d| d.home_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        Env {
            vars: std::env::vars().collect(),
            home,
            os: Os::current(),
        }
    }

    pub fn with_var(mut self, key: &str, value: &str) -> Env {
        self.vars.insert(key.to_string(), value.to_string());
        self
    }

    /// A variable that is set and not empty.
    pub fn var(&self, key: &str) -> Option<&str> {
        self.vars
            .get(key)
            .or_else(|| {
                if self.os == Os::Windows {
                    self.vars
                        .iter()
                        .find_map(|(name, value)| name.eq_ignore_ascii_case(key).then_some(value))
                } else {
                    None
                }
            })
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    }

    /// Expands a leading `~` to the home folder.
    pub fn expand(&self, p: &str) -> PathBuf {
        if p == "~" {
            self.home.clone()
        } else if let Some(rest) = p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\")) {
            self.home.join(rest)
        } else {
            PathBuf::from(p)
        }
    }

    /// Finds an executable on `PATH` (with `PATHEXT` on Windows).
    pub fn which(&self, program: &str) -> Option<PathBuf> {
        let candidate = Path::new(program);
        if candidate.components().count() > 1 {
            return is_executable(candidate).then(|| candidate.to_path_buf());
        }
        let sep = if self.os == Os::Windows { ';' } else { ':' };
        let exts: Vec<String> = if self.os == Os::Windows {
            // Windows cannot start a file without an extension (npm puts an `sh` script named
            // just `codex` next to `codex.cmd`), so the bare name is tried only when it has one.
            let mut v = Vec::new();
            if candidate.extension().is_some() {
                v.push(String::new());
            }
            v.extend(
                self.var("PATHEXT")
                    .unwrap_or(".COM;.EXE;.BAT;.CMD")
                    .split(';')
                    .filter(|e| !e.is_empty())
                    .map(str::to_ascii_lowercase),
            );
            v
        } else {
            vec![String::new()]
        };
        for dir in self.var("PATH")?.split(sep).filter(|d| !d.is_empty()) {
            for ext in &exts {
                let p = Path::new(dir).join(format!("{program}{ext}"));
                if is_executable(&p) {
                    return Some(p);
                }
            }
        }
        None
    }
}

#[cfg(unix)]
fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata()
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(p: &Path) -> bool {
    p.is_file()
}

// ---------------------------------------------------------------- locations ---

/// Where the tool keeps its own files (data-model persistence table).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    /// Config file candidates, first existing one wins.
    pub config: Vec<PathBuf>,
    pub cache: PathBuf,
    pub state: PathBuf,
}

const APP: &str = "sessiontower";

pub fn paths(env: &Env) -> Paths {
    let xdg = |var: &str, default: &[&str]| -> PathBuf {
        env.var(var).map(PathBuf::from).unwrap_or_else(|| {
            default
                .iter()
                .fold(env.home.clone(), |p, part| p.join(part))
        })
    };
    let config_override = env.var("SESSIONTOWER_CONFIG").map(PathBuf::from);
    match env.os {
        Os::Windows => {
            let roaming = env
                .var("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| env.home.join("AppData").join("Roaming"));
            let local = env
                .var("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| env.home.join("AppData").join("Local"));
            Paths {
                config: vec![
                    config_override.unwrap_or_else(|| roaming.join(APP).join("config.toml")),
                ],
                cache: local.join(APP).join("cache"),
                state: local.join(APP).join("state"),
            }
        }
        Os::MacOs => {
            let support = env
                .home
                .join("Library")
                .join("Application Support")
                .join(APP);
            Paths {
                config: match config_override {
                    Some(p) => vec![p],
                    None => vec![
                        xdg("XDG_CONFIG_HOME", &[".config"])
                            .join(APP)
                            .join("config.toml"),
                        support.join("config.toml"),
                    ],
                },
                cache: env
                    .var("XDG_CACHE_HOME")
                    .map(|p| PathBuf::from(p).join(APP))
                    .unwrap_or_else(|| env.home.join("Library").join("Caches").join(APP)),
                state: env
                    .var("XDG_STATE_HOME")
                    .map(|p| PathBuf::from(p).join(APP))
                    .unwrap_or_else(|| support.join("state")),
            }
        }
        Os::Linux => Paths {
            config: vec![config_override.unwrap_or_else(|| {
                xdg("XDG_CONFIG_HOME", &[".config"])
                    .join(APP)
                    .join("config.toml")
            })],
            cache: xdg("XDG_CACHE_HOME", &[".cache"]).join(APP),
            state: xdg("XDG_STATE_HOME", &[".local", "state"]).join(APP),
        },
    }
}

// ---------------------------------------------------------------- keys ---

/// The six rebindable actions of contracts/keys.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Action {
    Resume,
    Relay,
    NewSession,
    FolderToggle,
    PreviewToggle,
    ClearFilter,
}

impl Action {
    pub const ALL: [Action; 6] = [
        Action::Resume,
        Action::Relay,
        Action::NewSession,
        Action::FolderToggle,
        Action::PreviewToggle,
        Action::ClearFilter,
    ];

    pub fn config_key(self) -> &'static str {
        match self {
            Action::Resume => "resume",
            Action::Relay => "relay",
            Action::NewSession => "new_session",
            Action::FolderToggle => "folder_toggle",
            Action::PreviewToggle => "preview_toggle",
            Action::ClearFilter => "clear_filter",
        }
    }

    fn default_key(self) -> &'static str {
        match self {
            Action::Resume => "enter",
            Action::Relay => "tab",
            Action::NewSession => "ctrl-o",
            Action::FolderToggle => "ctrl-d",
            Action::PreviewToggle => "ctrl-t",
            Action::ClearFilter => "ctrl-u",
        }
    }
}

/// A key with modifiers, independent of any terminal library. `code` is a lowercase name
/// (`enter`, `tab`, `f5`, …) or a single character.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeySpec {
    pub code: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

const NAMED_KEYS: &[&str] = &[
    "enter",
    "tab",
    "backtab",
    "space",
    "backspace",
    "delete",
    "insert",
    "home",
    "end",
    "pageup",
    "pagedown",
    "up",
    "down",
    "left",
    "right",
    "esc",
];

impl KeySpec {
    pub fn parse(s: &str) -> Option<KeySpec> {
        let lower = s.trim().to_ascii_lowercase();
        let mut parts: Vec<&str> = lower.split('-').collect();
        // "ctrl--" would be ctrl + '-'; keep it simple: a trailing empty part means '-'.
        let mut code = match parts.pop()? {
            "" => "-".to_string(),
            c => c.to_string(),
        };
        let (mut ctrl, mut alt, mut shift) = (false, false, false);
        for m in parts.into_iter().filter(|m| !m.is_empty()) {
            match m {
                "ctrl" | "control" => ctrl = true,
                "alt" | "meta" | "option" => alt = true,
                "shift" => shift = true,
                _ => return None,
            }
        }
        // Canonicalize `shift-tab` and `backtab` to one representation.
        if (code == "tab" && shift) || code == "backtab" {
            code = "backtab".to_string();
            shift = false;
        }
        let valid = code.chars().count() == 1
            || NAMED_KEYS.contains(&code.as_str())
            || (code.starts_with('f')
                && code[1..].parse::<u8>().is_ok_and(|n| (1..=24).contains(&n)));
        valid.then_some(KeySpec {
            code,
            ctrl,
            alt,
            shift,
        })
    }

    /// Typed characters belong to the filter (contracts/keys.md).
    pub fn is_printable_without_modifier(&self) -> bool {
        !self.ctrl && !self.alt && (self.code.chars().count() == 1 || self.code == "space")
    }

    /// Keys reserved for quitting or unconditional navigation (contracts/keys.md).
    pub fn is_fixed_reserved(&self) -> bool {
        if self.ctrl && !self.alt && !self.shift && self.code == "c" {
            return true;
        }
        if !self.ctrl && !self.alt && !self.shift {
            return matches!(
                self.code.as_str(),
                "esc"
                    | "up"
                    | "down"
                    | "left"
                    | "right"
                    | "home"
                    | "end"
                    | "pageup"
                    | "pagedown"
                    | "backspace"
                    | "delete"
                    | "insert"
            );
        }
        self.code == "esc" && !self.ctrl && !self.alt
    }
}

impl fmt::Display for KeySpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ctrl {
            f.write_str("ctrl-")?;
        }
        if self.alt {
            f.write_str("alt-")?;
        }
        if self.shift {
            f.write_str("shift-")?;
        }
        f.write_str(&self.code)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyMap(BTreeMap<Action, KeySpec>);

impl Default for KeyMap {
    fn default() -> Self {
        KeyMap(
            Action::ALL
                .into_iter()
                .map(|a| {
                    (
                        a,
                        KeySpec::parse(a.default_key()).expect("valid default key"),
                    )
                })
                .collect(),
        )
    }
}

impl KeyMap {
    pub fn get(&self, action: Action) -> &KeySpec {
        &self.0[&action]
    }

    /// The action bound to a key, if any.
    pub fn action_for(&self, key: &KeySpec) -> Option<Action> {
        self.0.iter().find(|(_, k)| *k == key).map(|(a, _)| *a)
    }
}

// ---------------------------------------------------------------- config ---

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterExit {
    Shell,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Auto,
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewPos {
    Right,
    Bottom,
    Hidden,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiConfig {
    /// `auto` or a language tag.
    pub language: String,
    pub theme: Theme,
    pub screen_reader: bool,
    pub reduce_motion: bool,
    pub preview: PreviewPos,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchConfig {
    pub use_shell: bool,
    pub after_exit: AfterExit,
    pub ignore_esc_ms: u64,
}

/// `[agents.<id>]`: every field optional.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentConfig {
    pub enabled: bool,
    pub color: Option<Rgb>,
    pub glyph: Option<String>,
    pub resume: Option<String>,
    pub start: Option<String>,
    pub new: Option<String>,
    pub art: Option<PathBuf>,
    pub root: Option<String>,
    pub skills: Option<String>,
}

impl Default for AgentConfig {
    fn default() -> Self {
        AgentConfig {
            enabled: true,
            color: None,
            glyph: None,
            resume: None,
            start: None,
            new: None,
            art: None,
            root: None,
            skills: None,
        }
    }
}

/// `[relay]` settings controlling staged handoff bundles, retention, and export caps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayConfig {
    pub extra_secret_patterns: Vec<String>,
    pub stage_bundle: bool,
    pub bundle_ttl_hours: u64,
    pub max_bundles: usize,
    pub brief_turns: usize,
    pub clipboard_max_chars: usize,
}

impl Default for RelayConfig {
    fn default() -> Self {
        RelayConfig {
            extra_secret_patterns: Vec::new(),
            stage_bundle: true,
            bundle_ttl_hours: 24,
            max_bundles: 20,
            brief_turns: 8,
            clipboard_max_chars: 32_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub ui: UiConfig,
    pub launch: LaunchConfig,
    pub agents: BTreeMap<AgentId, AgentConfig>,
    pub keys: KeyMap,
    pub relay: RelayConfig,
    /// Problems found while reading, never fatal; `doctor` shows them in the interface
    /// language, and in English in its JSON.
    pub warnings: Vec<Text>,
    /// The file read, if any.
    pub source: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            ui: UiConfig {
                language: "auto".into(),
                theme: Theme::Auto,
                screen_reader: false,
                reduce_motion: false,
                preview: PreviewPos::Right,
            },
            launch: LaunchConfig {
                use_shell: true,
                after_exit: AfterExit::Shell,
                ignore_esc_ms: 400,
            },
            agents: AgentId::ALL
                .into_iter()
                .map(|a| (a, AgentConfig::default()))
                .collect(),
            keys: KeyMap::default(),
            relay: RelayConfig::default(),
            warnings: Vec::new(),
            source: None,
        }
    }
}

/// Built-in agent defaults (research R5, R9).
struct AgentDefaults {
    home: &'static [&'static str],
    home_var: Option<&'static str>,
    /// Skill folder: `None` = `<home>/skills`, else a path under the user's home folder.
    skills: Option<&'static [&'static str]>,
    program: &'static str,
    resume: &'static str,
    start: &'static str,
    new: &'static str,
    glyph: &'static str,
}

fn defaults(id: AgentId) -> AgentDefaults {
    match id {
        AgentId::Claude => AgentDefaults {
            home: &[".claude"],
            home_var: Some("CLAUDE_CONFIG_DIR"),
            skills: None,
            program: "claude",
            resume: "claude --resume {id}",
            start: "claude -n {name} {prompt}",
            new: "claude",
            glyph: "C",
        },
        AgentId::Codex => AgentDefaults {
            home: &[".codex"],
            home_var: Some("CODEX_HOME"),
            skills: None,
            program: "codex",
            resume: "codex resume {id}",
            start: "codex {prompt}",
            new: "codex",
            glyph: "X",
        },
        AgentId::Agy => AgentDefaults {
            home: &[".gemini", "antigravity-cli"],
            home_var: None,
            skills: Some(&[".gemini", "config", "skills"]),
            program: "agy",
            resume: "agy --conversation {id}",
            start: "agy -i {prompt}",
            new: "agy",
            glyph: "A",
        },
    }
}

/// First word of a command template: the program whose presence makes the agent "installed".
pub(crate) fn command_args(template: &str, os: Os) -> Option<Vec<String>> {
    let mut words = if os == Os::Windows {
        windows_command_args(template)?
    } else {
        shlex::split(template)?
    };
    if words.first().is_some_and(|word| word == "&") {
        words.remove(0);
    }
    (!words.is_empty()).then_some(words)
}

fn windows_command_args(template: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut chars = template.chars().peekable();
    while chars.peek().is_some() {
        if chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
            continue;
        }
        let mut word = String::new();
        let mut quote = None;
        while let Some(c) = chars.next() {
            match quote {
                Some(delimiter) if c == delimiter => {
                    if chars.peek() == Some(&delimiter) {
                        chars.next();
                        word.push(delimiter);
                    } else {
                        quote = None;
                    }
                }
                None if c.is_whitespace() => break,
                None if matches!(c, '\'' | '"') => quote = Some(c),
                _ => word.push(c),
            }
        }
        if quote.is_some() {
            return None;
        }
        words.push(word);
    }
    Some(words)
}

pub fn agent_installed(agent: &AgentSpec, env: &Env) -> bool {
    let command = command_args(&agent.resume_cmd, env.os);
    let program = command
        .as_ref()
        .map_or(defaults(agent.id).program, |args| args[0].as_str());
    env.which(program).is_some()
}

impl Config {
    /// Reads the first existing config file; no file means defaults.
    pub fn load(env: &Env) -> Config {
        for path in paths(env).config {
            match std::fs::read_to_string(&path) {
                Ok(text) => {
                    let mut cfg = Config::parse(&text);
                    cfg.source = Some(path);
                    return cfg;
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => {
                    let mut cfg = Config::default();
                    cfg.warnings.push(
                        Text::new("config-unreadable")
                            .arg("path", path.display().to_string())
                            .arg("detail", e.to_string()),
                    );
                    return cfg;
                }
            }
        }
        Config::default()
    }

    /// Parses config text. Invalid TOML gives defaults plus one warning; unknown keys and bad
    /// values are skipped with a warning each.
    pub fn parse(text: &str) -> Config {
        let mut cfg = Config::default();
        let table: toml::Table = match text.parse() {
            Ok(t) => t,
            Err(e) => {
                cfg.warnings
                    .push(Text::new("config-invalid-toml").arg("detail", e.message()));
                return cfg;
            }
        };
        let mut r = Reader {
            warnings: &mut cfg.warnings,
        };
        for (section, value) in &table {
            match section.as_str() {
                "ui" => r.section(section, value, |r, key, v| {
                    let ui = &mut cfg.ui;
                    match key {
                        "language" => r.string(v).map(|s| {
                            if crate::i18n::untranslated(&s) {
                                r.warn(Text::new("config-untranslated").arg("lang", s.as_str()));
                            }
                            ui.language = s;
                        }),
                        "theme" => r
                            .choice(
                                v,
                                &[
                                    ("auto", Theme::Auto),
                                    ("dark", Theme::Dark),
                                    ("light", Theme::Light),
                                ],
                            )
                            .map(|t| ui.theme = t),
                        "screen_reader" => r.bool(v).map(|b| ui.screen_reader = b),
                        "reduce_motion" => r.bool(v).map(|b| ui.reduce_motion = b),
                        "preview" => r
                            .choice(
                                v,
                                &[
                                    ("right", PreviewPos::Right),
                                    ("bottom", PreviewPos::Bottom),
                                    ("hidden", PreviewPos::Hidden),
                                ],
                            )
                            .map(|p| ui.preview = p),
                        _ => None,
                    }
                }),
                "launch" => r.section(section, value, |r, key, v| {
                    let l = &mut cfg.launch;
                    match key {
                        "use_shell" => r.bool(v).map(|b| l.use_shell = b),
                        "after_exit" => r
                            .choice(
                                v,
                                &[("shell", AfterExit::Shell), ("close", AfterExit::Close)],
                            )
                            .map(|a| l.after_exit = a),
                        "ignore_esc_ms" => r
                            .int(v)
                            .filter(|n| (0..=10_000).contains(n))
                            .map(|n| l.ignore_esc_ms = n as u64),
                        _ => None,
                    }
                }),
                "agents" => {
                    let Some(agents) = value.as_table() else {
                        r.warn(Text::new("config-not-table").arg("path", "agents"));
                        continue;
                    };
                    for (name, body) in agents {
                        let Ok(id) = name.parse::<AgentId>() else {
                            r.warn(
                                Text::new("config-unknown-agent")
                                    .arg("path", format!("agents.{name}")),
                            );
                            continue;
                        };
                        let path = format!("agents.{name}");
                        let a = cfg.agents.entry(id).or_default();
                        r.section(&path, body, |r, key, v| match key {
                            "enabled" => r.bool(v).map(|b| a.enabled = b),
                            "color" => r
                                .string(v)
                                .and_then(|s| s.parse::<Rgb>().ok())
                                .map(|c| a.color = Some(c)),
                            "glyph" => r
                                .string(v)
                                .filter(|g| crate::text::width(g) == 1)
                                .map(|g| a.glyph = Some(g)),
                            "resume" => r.string(v).map(|s| a.resume = Some(s)),
                            "start" => r.string(v).map(|s| a.start = Some(s)),
                            "new" => r.string(v).map(|s| a.new = Some(s)),
                            "art" => r.string(v).map(|s| a.art = Some(PathBuf::from(s))),
                            "root" => r.string(v).map(|s| a.root = Some(s)),
                            "skills" => r.string(v).map(|s| a.skills = Some(s)),
                            _ => None,
                        });
                    }
                }
                "keys" => {
                    let mut explicit: Vec<(Action, KeySpec)> = Vec::new();
                    r.section(section, value, |r, key, v| {
                        let action = Action::ALL.into_iter().find(|a| a.config_key() == key)?;
                        let spec = r.string(v).and_then(|s| KeySpec::parse(&s))?;
                        if spec.is_printable_without_modifier() {
                            // Known key, valid value, but not allowed: own warning, default kept.
                            r.warn(
                                Text::new("config-typed-key")
                                    .arg("path", format!("keys.{key}"))
                                    .arg("key", spec.to_string())
                                    .arg("default", cfg.keys.get(action).to_string()),
                            );
                            return Some(());
                        }
                        if spec.is_fixed_reserved() {
                            r.warn(
                                Text::new("config-fixed-key")
                                    .arg("path", format!("keys.{key}"))
                                    .arg("key", spec.to_string())
                                    .arg("default", cfg.keys.get(action).to_string()),
                            );
                            return Some(());
                        }
                        explicit.push((action, spec));
                        Some(())
                    });
                    // Sort by `Action::ALL` declaration order so duplicate-key precedence does not
                    // depend on TOML's alphabetical BTreeMap iteration.
                    explicit.sort_by_key(|(a, _)| *a);
                    // First validate duplicates among explicitly configured bindings (allowing
                    // intentional swaps between two explicitly configured actions), then reject
                    // collisions against untouched defaults.
                    let explicit_actions: std::collections::HashSet<Action> =
                        explicit.iter().map(|(a, _)| *a).collect();
                    let mut taken_explicit: HashMap<KeySpec, Action> = HashMap::new();
                    let mut accepted: Vec<(Action, KeySpec)> = Vec::new();
                    for (action, spec) in explicit {
                        if let Some(other) = taken_explicit.get(&spec) {
                            r.warn(
                                Text::new("config-duplicate-key")
                                    .arg("path", format!("keys.{}", action.config_key()))
                                    .arg("key", spec.to_string())
                                    .arg("other", format!("keys.{}", other.config_key()))
                                    .arg("default", cfg.keys.get(action).to_string()),
                            );
                            continue;
                        }
                        if let Some(untouched) = Action::ALL.into_iter().find(|other| {
                            !explicit_actions.contains(other) && cfg.keys.get(*other) == &spec
                        }) {
                            r.warn(
                                Text::new("config-duplicate-key")
                                    .arg("path", format!("keys.{}", action.config_key()))
                                    .arg("key", spec.to_string())
                                    .arg("other", format!("keys.{}", untouched.config_key()))
                                    .arg("default", cfg.keys.get(action).to_string()),
                            );
                            continue;
                        }
                        taken_explicit.insert(spec.clone(), action);
                        accepted.push((action, spec));
                    }
                    for (action, spec) in accepted {
                        cfg.keys.0.insert(action, spec);
                    }
                }
                "relay" => r.section(section, value, |r, key, v| match key {
                    "extra_secret_patterns" => {
                        let list = v.as_array()?;
                        let pats: Option<Vec<String>> = list
                            .iter()
                            .map(|p| p.as_str().map(str::to_string))
                            .collect();
                        let pats = pats?;
                        for p in &pats {
                            if regex::Regex::new(p).is_err() {
                                r.warn(Text::new("config-bad-regex").arg("pattern", p.as_str()));
                            }
                        }
                        cfg.relay.extra_secret_patterns = pats
                            .into_iter()
                            .filter(|p| regex::Regex::new(p).is_ok())
                            .collect();
                        Some(())
                    }
                    "stage_bundle" => r.bool(v).map(|b| cfg.relay.stage_bundle = b),
                    "bundle_ttl_hours" => r
                        .relay_range(key, v, 1, 720, 24)
                        .map(|n| cfg.relay.bundle_ttl_hours = n as u64),
                    "max_bundles" => r
                        .relay_range(key, v, 1, 200, 20)
                        .map(|n| cfg.relay.max_bundles = n as usize),
                    "brief_turns" => r
                        .relay_range(key, v, 1, 100, 8)
                        .map(|n| cfg.relay.brief_turns = n as usize),
                    "clipboard_max_chars" => r
                        .relay_range(key, v, 4_000, 200_000, 32_000)
                        .map(|n| cfg.relay.clipboard_max_chars = n as usize),
                    _ => None,
                }),
                _ => r.warn(Text::new("config-unknown-section").arg("path", section.as_str())),
            }
        }
        cfg
    }

    pub fn agents(&self, env: &Env) -> Vec<AgentSpec> {
        let mut agents = self.configured_agents(env);
        for agent in &mut agents {
            agent.installed = agent_installed(agent, env);
            agent.skill_installed = agent
                .skill_dir
                .join("sessiontower")
                .join("SKILL.md")
                .is_file();
        }
        agents
    }

    /// The enabled agents in built-in order, before probing executables and skill folders.
    pub fn configured_agents(&self, env: &Env) -> Vec<AgentSpec> {
        AgentId::ALL
            .into_iter()
            .filter_map(|id| {
                let c = self.agents.get(&id).cloned().unwrap_or_default();
                if !c.enabled {
                    return None;
                }
                let d = defaults(id);
                let (home, skill_dir) = self.agent_home_and_skills(id, env);
                let resume_cmd = c.resume.clone().unwrap_or_else(|| d.resume.into());
                Some(AgentSpec {
                    id,
                    display_name: id.display_name().into(),
                    installed: false,
                    skill_installed: false,
                    home,
                    home_from_config: c.root.is_some(),
                    skill_dir,
                    start_cmd: c.start.clone().unwrap_or_else(|| d.start.into()),
                    new_cmd: c.new.clone().unwrap_or_else(|| d.new.into()),
                    resume_cmd,
                    color: c.color,
                    glyph: c.glyph.clone().unwrap_or_else(|| d.glyph.into()),
                })
            })
            .collect()
    }

    fn agent_home_and_skills(&self, id: AgentId, env: &Env) -> (PathBuf, PathBuf) {
        let c = self.agents.get(&id).cloned().unwrap_or_default();
        let d = defaults(id);
        let home = c
            .root
            .as_deref()
            .map(|r| env.expand(r))
            .or_else(|| d.home_var.and_then(|v| env.var(v)).map(PathBuf::from))
            .unwrap_or_else(|| d.home.iter().fold(env.home.clone(), |p, s| p.join(s)));
        let skill_dir = c
            .skills
            .as_deref()
            .map(|s| env.expand(s))
            .unwrap_or_else(|| match d.skills {
                Some(parts) => parts.iter().fold(env.home.clone(), |p, s| p.join(s)),
                None => home.join("skills"),
            });
        (home, skill_dir)
    }

    /// Forbidden write roots: ALL `AgentId::ALL` (enabled and disabled) homes and skill folders,
    /// plus `paths(env).cache`. Deliberately excludes `paths(env).state` so registry and lock
    /// files can live there.
    pub fn protected_paths(&self, env: &Env) -> Vec<PathBuf> {
        let mut out = Vec::with_capacity(AgentId::ALL.len() * 2 + 1);
        for id in AgentId::ALL {
            let (home, skill_dir) = self.agent_home_and_skills(id, env);
            if !out.contains(&home) {
                out.push(home);
            }
            if !out.contains(&skill_dir) {
                out.push(skill_dir);
            }
        }
        let cache = paths(env).cache;
        if !out.contains(&cache) {
            out.push(cache);
        }
        out
    }

    /// Art file configured for an agent, if any.
    pub fn art(&self, id: AgentId, env: &Env) -> Option<PathBuf> {
        self.agents
            .get(&id)
            .and_then(|a| a.art.as_ref())
            .map(|p| env.expand(&p.to_string_lossy()))
    }
}

/// Walks one table, warning on unknown keys and on values of the wrong type.
struct Reader<'w> {
    warnings: &'w mut Vec<Text>,
}

impl Reader<'_> {
    fn warn(&mut self, warning: Text) {
        self.warnings.push(warning);
    }

    /// Calls `f` for each key; `f` returns `None` for an unknown key or a bad value.
    fn section<F>(&mut self, path: &str, value: &toml::Value, mut f: F)
    where
        F: FnMut(&mut Reader<'_>, &str, &toml::Value) -> Option<()>,
    {
        let Some(t) = value.as_table() else {
            self.warn(Text::new("config-not-table").arg("path", path));
            return;
        };
        for (key, v) in t {
            let before = self.warnings.len();
            let ok = f(self, key, v).is_some();
            if !ok && self.warnings.len() == before {
                self.warn(Text::new("config-unknown-key").arg("path", format!("{path}.{key}")));
            }
        }
    }

    fn string(&self, v: &toml::Value) -> Option<String> {
        v.as_str().map(str::to_string)
    }

    fn bool(&self, v: &toml::Value) -> Option<bool> {
        v.as_bool()
    }

    fn int(&self, v: &toml::Value) -> Option<i64> {
        v.as_integer()
    }

    fn relay_range(
        &mut self,
        key: &str,
        v: &toml::Value,
        min: i64,
        max: i64,
        default: i64,
    ) -> Option<i64> {
        let n = self.int(v)?;
        if (min..=max).contains(&n) {
            Some(n)
        } else {
            self.warn(
                Text::new("config-relay-range")
                    .arg("path", format!("relay.{key}"))
                    .arg("value", n.to_string())
                    .arg("min", min.to_string())
                    .arg("max", max.to_string())
                    .arg("default", default.to_string()),
            );
            Some(default)
        }
    }

    fn choice<T: Copy>(&self, v: &toml::Value, options: &[(&str, T)]) -> Option<T> {
        let s = v.as_str()?;
        options.iter().find(|(k, _)| *k == s).map(|(_, t)| *t)
    }
}
