//! Shared data types (data-model.md). Timestamps are Unix milliseconds (UTC).

use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

/// data-model `AgentId`. Serialised as a lowercase string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentId {
    Claude,
    Codex,
    Agy,
}

impl AgentId {
    /// Built-in order, also the card order of contracts/keys.md.
    pub const ALL: [AgentId; 3] = [AgentId::Claude, AgentId::Codex, AgentId::Agy];

    pub fn as_str(self) -> &'static str {
        match self {
            AgentId::Claude => "claude",
            AgentId::Codex => "codex",
            AgentId::Agy => "agy",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            AgentId::Claude => "Claude Code",
            AgentId::Codex => "Codex",
            AgentId::Agy => "Antigravity",
        }
    }
}

impl fmt::Display for AgentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AgentId {
    type Err = ModelError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        AgentId::ALL
            .into_iter()
            .find(|a| a.as_str() == s)
            .ok_or_else(|| ModelError::UnknownAgent(s.to_string()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelError {
    UnknownAgent(String),
    EmptyId,
    MultiLineTitle,
    GlyphWidth(String),
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelError::UnknownAgent(s) => write!(f, "unknown agent `{s}`"),
            ModelError::EmptyId => f.write_str("session id is empty"),
            ModelError::MultiLineTitle => f.write_str("session title spans several lines"),
            ModelError::GlyphWidth(g) => write!(f, "glyph `{g}` is not one terminal cell wide"),
        }
    }
}

impl std::error::Error for ModelError {}

/// RGB colour from config (`#rrggbb`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl FromStr for Rgb {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let hex = s.strip_prefix('#').unwrap_or(s);
        if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("`{s}` is not a #rrggbb colour"));
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0);
        Ok(Rgb(byte(0), byte(2), byte(4)))
    }
}

/// data-model `AgentSpec`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentSpec {
    pub id: AgentId,
    pub display_name: String,
    pub home: PathBuf,
    /// `home` comes from `agents.<id>.root`, so launched agents are pointed at it.
    pub home_from_config: bool,
    pub skill_dir: PathBuf,
    pub installed: bool,
    pub resume_cmd: String,
    pub start_cmd: String,
    pub new_cmd: String,
    pub color: Option<Rgb>,
    pub glyph: String,
    pub skill_installed: bool,
}

impl AgentSpec {
    /// Checks the constraints data-model.md puts on configurable fields.
    pub fn validate(&self) -> Result<(), ModelError> {
        if crate::text::width(&self.glyph) != 1 {
            return Err(ModelError::GlyphWidth(self.glyph.clone()));
        }
        Ok(())
    }
}

/// data-model `Session`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub agent: AgentId,
    pub id: String,
    pub title: String,
    pub cwd: Option<PathBuf>,
    pub first_at: Option<i64>,
    pub last_at: Option<i64>,
    pub user_turns: u32,
    pub user_texts: Vec<String>,
    pub transcript: PathBuf,
    pub diverged: bool,
    pub is_subagent: bool,
    pub warnings: u32,
}

/// Placeholder title when neither the agent nor the first prompt gives one.
pub const UNTITLED: &str = "(untitled)";

impl Session {
    /// A session with the required fields; the rest start empty.
    pub fn new(
        agent: AgentId,
        id: impl Into<String>,
        transcript: impl Into<PathBuf>,
    ) -> Result<Self, ModelError> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(ModelError::EmptyId);
        }
        Ok(Session {
            agent,
            id,
            title: UNTITLED.to_string(),
            cwd: None,
            first_at: None,
            last_at: None,
            user_turns: 0,
            user_texts: Vec::new(),
            transcript: transcript.into(),
            diverged: false,
            is_subagent: false,
            warnings: 0,
        })
    }

    /// Sets the title; it must be one line (callers flatten agent titles first).
    pub fn set_title(&mut self, title: impl Into<String>) -> Result<(), ModelError> {
        let title = title.into();
        if title.contains(['\n', '\r']) {
            return Err(ModelError::MultiLineTitle);
        }
        let title = title.trim();
        self.title = if title.is_empty() {
            UNTITLED.to_string()
        } else {
            title.to_string()
        };
        Ok(())
    }

    /// `<agent>:<id>`, the reference form of contracts/cli.md.
    pub fn reference(&self) -> String {
        format!("{}:{}", self.agent, self.id)
    }
}

/// data-model `Turn.role`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
    Tool,
}

/// data-model `Turn`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub role: Role,
    pub at: Option<i64>,
    pub text: String,
}

/// data-model `ListScope`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ListScope {
    #[default]
    All,
    CurrentFolder(PathBuf),
}

impl ListScope {
    pub fn toggled(&self, current: &std::path::Path) -> ListScope {
        match self {
            ListScope::All => ListScope::CurrentFolder(current.to_path_buf()),
            ListScope::CurrentFolder(_) => ListScope::All,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_id_round_trips_as_lowercase() {
        for a in AgentId::ALL {
            assert_eq!(a.as_str().parse::<AgentId>().unwrap(), a);
            assert_eq!(serde_json::to_string(&a).unwrap(), format!("\"{a}\""));
        }
        assert!("gemini".parse::<AgentId>().is_err());
    }

    #[test]
    fn session_rejects_empty_id_and_multiline_title() {
        assert_eq!(
            Session::new(AgentId::Codex, " ", "x").unwrap_err(),
            ModelError::EmptyId
        );
        let mut s = Session::new(AgentId::Codex, "abc", "x").unwrap();
        assert_eq!(s.set_title("a\nb").unwrap_err(), ModelError::MultiLineTitle);
        s.set_title("   ").unwrap();
        assert_eq!(s.title, UNTITLED);
        s.set_title(" Fix login ").unwrap();
        assert_eq!(s.title, "Fix login");
        assert_eq!(s.reference(), "codex:abc");
    }

    #[test]
    fn glyph_must_be_one_cell() {
        let mut spec = AgentSpec {
            id: AgentId::Claude,
            display_name: "Claude Code".into(),
            home: PathBuf::new(),
            home_from_config: false,
            skill_dir: PathBuf::new(),
            installed: true,
            resume_cmd: String::new(),
            start_cmd: String::new(),
            new_cmd: String::new(),
            color: None,
            glyph: "C".into(),
            skill_installed: false,
        };
        assert!(spec.validate().is_ok());
        spec.glyph = "한".into();
        assert!(spec.validate().is_err());
        spec.glyph = "CC".into();
        assert!(spec.validate().is_err());
    }

    #[test]
    fn rgb_parses_hex() {
        assert_eq!("#b35c00".parse::<Rgb>().unwrap(), Rgb(0xb3, 0x5c, 0x00));
        assert!("b35c0".parse::<Rgb>().is_err());
    }

    #[test]
    fn scope_toggles() {
        let here = std::path::Path::new("/w");
        let s = ListScope::All.toggled(here);
        assert_eq!(s, ListScope::CurrentFolder(here.into()));
        assert_eq!(s.toggled(here), ListScope::All);
    }
}
