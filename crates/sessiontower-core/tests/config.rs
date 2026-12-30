//! Agent homes, skill folders and config keys (data-model.md `AgentSpec.home`,
//! `AgentSpec.skill_dir`, `AgentSpec.installed`; contracts/config.md, contracts/keys.md).

use sessiontower_core::config::{Action, Config, Env, Os, paths};
use sessiontower_core::index::Index;
use sessiontower_core::model::AgentId;
use std::path::{Path, PathBuf};

fn home() -> PathBuf {
    PathBuf::from("/h")
}

fn env() -> Env {
    Env::new(home(), Os::Linux)
}

fn spec(cfg: &Config, env: &Env, id: AgentId) -> Option<sessiontower_core::model::AgentSpec> {
    cfg.agents(env).into_iter().find(|a| a.id == id)
}

#[test]
fn defaults_without_config_or_variables() {
    let cfg = Config::parse("");
    let e = env();
    assert_eq!(
        spec(&cfg, &e, AgentId::Claude).unwrap().home,
        home().join(".claude")
    );
    assert_eq!(
        spec(&cfg, &e, AgentId::Codex).unwrap().home,
        home().join(".codex")
    );
    let agy = spec(&cfg, &e, AgentId::Agy).unwrap();
    assert_eq!(agy.home, home().join(".gemini/antigravity-cli"));
    assert!(cfg.warnings.is_empty());
}

#[test]
fn variable_beats_default_and_config_beats_variable() {
    let e = env()
        .with_var("CLAUDE_CONFIG_DIR", "/moved/claude")
        .with_var("CODEX_HOME", "/moved/codex");
    let cfg = Config::parse("");
    assert_eq!(
        spec(&cfg, &e, AgentId::Claude).unwrap().home,
        Path::new("/moved/claude")
    );
    assert_eq!(
        spec(&cfg, &e, AgentId::Codex).unwrap().home,
        Path::new("/moved/codex")
    );

    let cfg = Config::parse("[agents.codex]\nroot = \"~/cfg-codex\"\n");
    assert_eq!(
        spec(&cfg, &e, AgentId::Codex).unwrap().home,
        home().join("cfg-codex")
    );
}

#[test]
fn antigravity_uses_config_or_default_only() {
    // No variable exists for Antigravity; an unrelated one must not move it.
    let e = env().with_var("GEMINI_HOME", "/elsewhere");
    let cfg = Config::parse("");
    assert_eq!(
        spec(&cfg, &e, AgentId::Agy).unwrap().home,
        home().join(".gemini/antigravity-cli")
    );
    let cfg = Config::parse("[agents.agy]\nroot = \"/data/agy\"\n");
    assert_eq!(
        spec(&cfg, &e, AgentId::Agy).unwrap().home,
        Path::new("/data/agy")
    );
}

#[test]
fn skill_dir_defaults_per_agent_and_follows_config() {
    let e = env().with_var("CODEX_HOME", "/moved/codex");
    let cfg = Config::parse("");
    assert_eq!(
        spec(&cfg, &e, AgentId::Claude).unwrap().skill_dir,
        home().join(".claude/skills")
    );
    assert_eq!(
        spec(&cfg, &e, AgentId::Codex).unwrap().skill_dir,
        Path::new("/moved/codex/skills")
    );
    assert_eq!(
        spec(&cfg, &e, AgentId::Agy).unwrap().skill_dir,
        home().join(".gemini/config/skills")
    );

    let cfg = Config::parse("[agents.agy]\nskills = \"~/my-skills\"\n");
    assert_eq!(
        spec(&cfg, &e, AgentId::Agy).unwrap().skill_dir,
        home().join("my-skills")
    );
}

#[test]
fn disabled_agent_is_removed() {
    let cfg = Config::parse("[agents.codex]\nenabled = false\n");
    let ids: Vec<_> = cfg.agents(&env()).into_iter().map(|a| a.id).collect();
    assert_eq!(ids, vec![AgentId::Claude, AgentId::Agy]);
}

#[test]
fn disabled_agent_sessions_are_not_listed_fresh_or_warm() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let config = |codex_enabled: bool| {
        Config::parse(&format!(
            "[agents.claude]\nroot = '{}'\n[agents.codex]\nroot = '{}'\nenabled = {codex_enabled}\n[agents.agy]\nenabled = false\n",
            fixtures.join("claude/v1").display(),
            fixtures.join("codex/v1").display(),
        ))
        .agents(&env())
    };
    let has_codex = |sessions: &[sessiontower_core::model::Session]| {
        sessions.iter().any(|s| s.agent == AgentId::Codex)
    };
    let cache = tempfile::tempdir().unwrap();
    let mut index = Index::default();
    assert!(has_codex(
        &index.refresh(&config(true), cache.path()).sessions
    ));

    // Warm rows from an index built while Codex was on are filtered by the current agents.
    let off = config(false);
    let warm = index.sessions_for(&off);
    assert!(!warm.is_empty() && !has_codex(&warm));
    let fresh = Index::default().refresh(&off, cache.path()).sessions;
    assert!(!fresh.is_empty() && !has_codex(&fresh));
}

#[test]
fn configured_commands_and_glyph_replace_defaults() {
    let cfg = Config::parse(
        "[agents.claude]\nresume = \"cl -r {id}\"\nstart = \"cl {prompt}\"\nnew = \"cl\"\nglyph = \"K\"\ncolor = \"#102030\"\n",
    );
    let c = spec(&cfg, &env(), AgentId::Claude).unwrap();
    assert_eq!(c.resume_cmd, "cl -r {id}");
    assert_eq!(c.start_cmd, "cl {prompt}");
    assert_eq!(c.new_cmd, "cl");
    assert_eq!(c.glyph, "K");
    assert_eq!(
        c.color,
        Some(sessiontower_core::model::Rgb(0x10, 0x20, 0x30))
    );
    assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
}

#[test]
fn bad_glyph_falls_back_with_warning() {
    let cfg = Config::parse("[agents.codex]\nglyph = \"XX\"\n");
    assert_eq!(spec(&cfg, &env(), AgentId::Codex).unwrap().glyph, "X");
    assert_eq!(cfg.warnings.len(), 1);
}

#[test]
fn unknown_keys_and_bad_toml_are_warnings_not_failures() {
    let cfg = Config::parse("[ui]\nlanguge = \"ko\"\n[nonsense]\nx = 1\n");
    assert_eq!(cfg.warnings.len(), 2, "{:?}", cfg.warnings);
    assert!(
        cfg.warnings
            .iter()
            .any(|w| w.to_string().contains("ui.languge"))
    );

    let cfg = Config::parse("[ui\nlanguage=");
    assert_eq!(cfg.warnings.len(), 1);
    assert_eq!(cfg.ui.language, "auto");

    // A language with no translation is kept (it means English) and reported.
    let cfg = Config::parse("[ui]\nlanguage = \"kr\"\n");
    assert_eq!(cfg.ui.language, "kr");
    assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
    assert!(cfg.warnings[0].to_string().contains("`kr`"));
    for fine in ["auto", "Auto", "ko-KR", "en"] {
        let cfg = Config::parse(&format!("[ui]\nlanguage = \"{fine}\"\n"));
        assert!(cfg.warnings.is_empty(), "{fine}: {:?}", cfg.warnings);
    }
}

#[test]
fn key_bindings_resolve_and_printable_keys_are_ignored() {
    let cfg = Config::parse("[keys]\nrelay = \"ctrl-r\"\nresume = \"x\"\n");
    assert_eq!(cfg.keys.get(Action::Relay).to_string(), "ctrl-r");
    // A printable key without Ctrl/Alt belongs to the filter: ignored, default kept.
    assert_eq!(cfg.keys.get(Action::Resume).to_string(), "enter");
    assert_eq!(cfg.warnings.len(), 1);
    assert!(cfg.warnings[0].to_string().contains("keys.resume"));
    assert_eq!(cfg.keys.get(Action::FolderToggle).to_string(), "ctrl-d");
}

#[test]
fn launch_settings_are_read() {
    let cfg =
        Config::parse("[launch]\nignore_esc_ms = 250\nafter_exit = \"close\"\nuse_shell = false\n");
    assert_eq!(cfg.launch.ignore_esc_ms, 250);
    assert!(!cfg.launch.use_shell);
    assert_eq!(
        cfg.launch.after_exit,
        sessiontower_core::config::AfterExit::Close
    );
    assert_eq!(Config::parse("").launch.ignore_esc_ms, 400);
}

#[test]
fn installed_follows_path() {
    let dir = tempfile::tempdir().unwrap();
    let exe = if cfg!(windows) { "codex.exe" } else { "codex" };
    std::fs::write(dir.path().join(exe), b"").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir.path().join(exe), std::fs::Permissions::from_mode(0o755))
            .unwrap();
    }
    let e = Env::new(home(), Os::current())
        .with_var("PATH", dir.path().to_str().unwrap())
        .with_var("PATHEXT", ".EXE");
    let cfg = Config::parse("");
    assert!(spec(&cfg, &e, AgentId::Codex).unwrap().installed);
    assert!(!spec(&cfg, &e, AgentId::Claude).unwrap().installed);
}

#[test]
fn config_cache_and_state_locations() {
    let e = Env::new(home(), Os::Linux);
    let p = paths(&e);
    assert_eq!(
        p.config,
        vec![home().join(".config/sessiontower/config.toml")]
    );
    assert_eq!(p.cache, home().join(".cache/sessiontower"));
    assert_eq!(p.state, home().join(".local/state/sessiontower"));

    let e = Env::new(home(), Os::Linux).with_var("SESSIONTOWER_CONFIG", "/x/c.toml");
    assert_eq!(paths(&e).config, vec![PathBuf::from("/x/c.toml")]);

    let e = Env::new(home(), Os::MacOs);
    let p = paths(&e);
    assert_eq!(p.config.len(), 2);
    assert_eq!(p.cache, home().join("Library/Caches/sessiontower"));

    let e = Env::new(home(), Os::Windows)
        .with_var("APPDATA", "/h/AppData/Roaming")
        .with_var("LOCALAPPDATA", "/h/AppData/Local");
    let p = paths(&e);
    assert_eq!(
        p.config,
        vec![PathBuf::from("/h/AppData/Roaming/sessiontower/config.toml")]
    );
    assert_eq!(
        p.cache,
        PathBuf::from("/h/AppData/Local/sessiontower/cache")
    );
    assert_eq!(
        p.state,
        PathBuf::from("/h/AppData/Local/sessiontower/state")
    );
}

#[cfg(windows)]
#[test]
fn windows_which_skips_files_without_an_extension() {
    use sessiontower_core::config::{Env, Os};
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("codex"), "#!/bin/sh").unwrap();
    std::fs::write(dir.path().join("codex.cmd"), "@echo off").unwrap();
    let env = Env::new("C:/home", Os::Windows)
        .with_var("PATH", &dir.path().to_string_lossy())
        .with_var("PATHEXT", ".EXE;.CMD");
    assert_eq!(env.which("codex"), Some(dir.path().join("codex.cmd")));
}

#[test]
fn key_bindings_canonicalize_backtab_and_reject_fixed_or_duplicate_keys() {
    use sessiontower_core::config::KeySpec;
    assert_eq!(KeySpec::parse("shift-tab"), KeySpec::parse("backtab"));
    assert_eq!(KeySpec::parse("shift-backtab"), KeySpec::parse("backtab"));
    assert!(!KeySpec::parse("backtab").unwrap().shift);

    // Fixed reserved keys are rejected with defaults kept.
    let cfg =
        Config::parse("[keys]\nrelay = \"esc\"\nresume = \"ctrl-c\"\nfolder_toggle = \"up\"\n");
    assert_eq!(cfg.keys.get(Action::Relay).to_string(), "tab");
    assert_eq!(cfg.keys.get(Action::Resume).to_string(), "enter");
    assert_eq!(cfg.keys.get(Action::FolderToggle).to_string(), "ctrl-d");
    assert_eq!(cfg.warnings.len(), 3, "{:?}", cfg.warnings);

    // Duplicate explicit bindings reject the second.
    let cfg = Config::parse("[keys]\nrelay = \"ctrl-r\"\nnew_session = \"ctrl-r\"\n");
    assert_eq!(cfg.keys.get(Action::Relay).to_string(), "ctrl-r");
    assert_eq!(cfg.keys.get(Action::NewSession).to_string(), "ctrl-o");
    assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);

    // Colliding with an untouched default is rejected.
    let cfg = Config::parse("[keys]\nrelay = \"ctrl-d\"\n");
    assert_eq!(cfg.keys.get(Action::Relay).to_string(), "tab");
    assert_eq!(cfg.keys.get(Action::FolderToggle).to_string(), "ctrl-d");
    assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);

    // Swapping two explicitly bound actions is allowed.
    let cfg = Config::parse("[keys]\nresume = \"tab\"\nrelay = \"enter\"\n");
    assert_eq!(cfg.keys.get(Action::Resume).to_string(), "tab");
    assert_eq!(cfg.keys.get(Action::Relay).to_string(), "enter");
    assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
}

#[test]
fn relay_defaults_and_valid_overrides() {
    let cfg = Config::parse("");
    assert!(cfg.relay.stage_bundle);
    assert_eq!(cfg.relay.bundle_ttl_hours, 24);
    assert_eq!(cfg.relay.max_bundles, 20);
    assert_eq!(cfg.relay.brief_turns, 8);
    assert_eq!(cfg.relay.clipboard_max_chars, 32_000);
    assert!(cfg.relay.extra_secret_patterns.is_empty());
    assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);

    let cfg = Config::parse(
        "[relay]\n\
         stage_bundle = false\n\
         bundle_ttl_hours = 48\n\
         max_bundles = 5\n\
         brief_turns = 12\n\
         clipboard_max_chars = 64000\n\
         extra_secret_patterns = ['MockTok[0-9]+']\n",
    );
    assert!(!cfg.relay.stage_bundle);
    assert_eq!(cfg.relay.bundle_ttl_hours, 48);
    assert_eq!(cfg.relay.max_bundles, 5);
    assert_eq!(cfg.relay.brief_turns, 12);
    assert_eq!(cfg.relay.clipboard_max_chars, 64_000);
    assert_eq!(cfg.relay.extra_secret_patterns, vec!["MockTok[0-9]+"]);
    assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
}

#[test]
fn relay_out_of_range_values_fall_back_with_warnings() {
    let cfg = Config::parse(
        "[relay]\n\
         bundle_ttl_hours = 0\n\
         max_bundles = 0\n\
         brief_turns = 0\n\
         clipboard_max_chars = 3999\n",
    );
    assert_eq!(cfg.relay.bundle_ttl_hours, 24);
    assert_eq!(cfg.relay.max_bundles, 20);
    assert_eq!(cfg.relay.brief_turns, 8);
    assert_eq!(cfg.relay.clipboard_max_chars, 32_000);
    assert_eq!(cfg.warnings.len(), 4, "{:?}", cfg.warnings);

    let cfg = Config::parse(
        "[relay]\n\
         bundle_ttl_hours = 721\n\
         max_bundles = 201\n\
         brief_turns = 101\n\
         clipboard_max_chars = 200001\n",
    );
    assert_eq!(cfg.relay.bundle_ttl_hours, 24);
    assert_eq!(cfg.relay.max_bundles, 20);
    assert_eq!(cfg.relay.brief_turns, 8);
    assert_eq!(cfg.relay.clipboard_max_chars, 32_000);
    assert_eq!(cfg.warnings.len(), 4, "{:?}", cfg.warnings);
}

#[test]
fn protected_paths_include_disabled_agents_and_cache_but_not_state() {
    let e = env()
        .with_var("CLAUDE_CONFIG_DIR", "/moved/claude")
        .with_var("CODEX_HOME", "/moved/codex");
    let cfg = Config::parse(
        "[agents.claude]\nenabled = false\n\
         [agents.agy]\nenabled = false\nroot = \"~/custom-agy\"\nskills = \"~/custom-agy-skills\"\n",
    );
    let protected = cfg.protected_paths(&e);
    let p = paths(&e);
    assert!(protected.contains(&PathBuf::from("/moved/claude")));
    assert!(protected.contains(&PathBuf::from("/moved/claude/skills")));
    assert!(protected.contains(&PathBuf::from("/moved/codex")));
    assert!(protected.contains(&PathBuf::from("/moved/codex/skills")));
    assert!(protected.contains(&home().join("custom-agy")));
    assert!(protected.contains(&home().join("custom-agy-skills")));
    assert!(protected.contains(&p.cache));
    assert!(!protected.contains(&p.state));
}
