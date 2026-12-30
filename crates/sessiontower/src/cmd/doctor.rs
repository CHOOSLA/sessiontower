//! `doctor` command (contracts/cli.md).

use super::{Context, skill};
use crate::tui::theme::color_warnings;
use serde::Serialize;
use sessiontower_core::{
    handoff::{self, HandoffRegistry},
    index::INDEX_FILE,
    model::AgentId,
    state::{self, LaunchStats},
    text::terminal_line,
};
use std::{fs, path::PathBuf, process::ExitCode};

#[derive(Serialize)]
struct SkillWarning {
    agent: AgentId,
    folder: PathBuf,
}

#[derive(Serialize)]
struct AgentReport {
    id: AgentId,
    installed: bool,
    root: PathBuf,
    sessions: usize,
    warnings: u64,
    skill_installed: bool,
}

pub(crate) fn run(ctx: &Context, json: bool) -> ExitCode {
    let refresh = ctx.refresh();
    let agents = ctx.config.agents(&ctx.env);
    let reports: Vec<_> = agents
        .iter()
        .map(|agent| {
            let rows = refresh.sessions.iter().filter(|row| row.agent == agent.id);
            AgentReport {
                id: agent.id,
                installed: agent.installed,
                root: agent.home.clone(),
                sessions: rows.clone().count(),
                warnings: u64::from(*refresh.store_warnings.get(&agent.id).unwrap_or(&0))
                    + rows.map(|row| u64::from(row.warnings)).sum::<u64>(),
                skill_installed: agent.skill_installed,
            }
        })
        .collect();
    let colors = color_warnings(&ctx.env, ctx.config.ui.theme, &ctx.paths.state, &agents);
    // Installed skills older than this binary (contracts/skill.md); edited or foreign folders
    // are the user's and are not reported.
    let skills: Vec<_> = agents
        .iter()
        .map(|a| SkillWarning {
            agent: a.id,
            folder: skill::folder(a),
        })
        .filter(|w| skill::state(&w.folder) == skill::State::Outdated)
        .collect();
    let last_launch = LaunchStats::read(&ctx.paths.state);
    let bytes = fs::metadata(ctx.paths.cache.join(INDEX_FILE)).map_or(0, |m| m.len());
    let protected = ctx.config.protected_paths(&ctx.env);
    let temp_root = handoff::temp_handoff_root(&ctx.env, &ctx.paths.state);
    let sweep = HandoffRegistry::sweep_and_save(
        &ctx.paths.state,
        std::slice::from_ref(&temp_root),
        &protected,
        state::now_ms(),
        ctx.config.relay.bundle_ttl_hours,
        ctx.config.relay.max_bundles,
        false,
    )
    .unwrap_or_default();
    let reg_roots: std::collections::HashSet<PathBuf> =
        HandoffRegistry::read_only(&ctx.paths.state)
            .map(|r| r.bundles.into_iter().map(|b| b.root_dir).collect())
            .unwrap_or_default();
    let handoff_bundles = serde_json::json!({
        "active": sweep.remaining_bundles,
        "expired_removed": sweep.removed_bundles,
        "roots": reg_roots.len(),
        "skipped_unverified": sweep.skipped_unverified,
        "corrupt_backups": sweep.corrupt_backups,
    });
    if json {
        println!(
            "{}",
            serde_json::json!({
                "version": 1,
                "agents": reports,
                "cache": {"path": ctx.paths.cache, "entries": refresh.sessions.len(), "bytes": bytes},
                "state": {"path": ctx.paths.state},
                "last_launch": last_launch,
                "handoff_bundles": handoff_bundles,
                "config_warnings": ctx.config.warnings.iter().map(ToString::to_string).collect::<Vec<_>>(),
                "color_warnings": colors,
                "skill_warnings": skills,
            })
        );
    } else {
        for agent in &reports {
            let installed = ctx.lang.t(if agent.installed {
                "doctor-installed"
            } else {
                "doctor-unavailable"
            });
            let path = agent.root.to_string_lossy();
            let root = terminal_line(&path);
            println!(
                "{}",
                ctx.lang.t_args(
                    "doctor-agent",
                    &[
                        ("agent", agent.id.display_name().into()),
                        ("installed", installed.into()),
                        ("sessions", (agent.sessions as u64).into()),
                        ("warnings", agent.warnings.into()),
                        ("root", root.into()),
                    ]
                )
            );
        }
        for warning in &colors {
            println!(
                "{}",
                ctx.lang.t_args(
                    "doctor-color",
                    &[
                        ("agent", warning.agent.display_name().into()),
                        ("color", warning.color.as_str().into()),
                        ("ratio", format!("{:.2}", warning.ratio).into()),
                        ("background", warning.background.as_str().into()),
                    ]
                )
            );
        }
        for warning in &skills {
            let folder = warning.folder.to_string_lossy();
            println!(
                "{}",
                ctx.lang.t_args(
                    "doctor-skill-outdated",
                    &[
                        ("agent", warning.agent.display_name().into()),
                        ("folder", terminal_line(&folder).into()),
                    ]
                )
            );
        }
        for warning in &ctx.config.warnings {
            println!(
                "{}",
                ctx.lang.t_args(
                    "doctor-warning",
                    &[("detail", terminal_line(&warning.render(&ctx.lang)).into())]
                )
            );
        }
        println!(
            "{}",
            ctx.lang.t_args(
                "doctor-paths",
                &[
                    (
                        "cache",
                        terminal_line(&ctx.paths.cache.to_string_lossy()).into()
                    ),
                    (
                        "state",
                        terminal_line(&ctx.paths.state.to_string_lossy()).into()
                    ),
                ]
            )
        );
        println!(
            "{}",
            ctx.lang.t_args(
                "doctor-handoff-bundles",
                &[
                    ("active", (sweep.remaining_bundles as u64).into()),
                    ("expired", (sweep.removed_bundles as u64).into()),
                    ("roots", (reg_roots.len() as u64).into()),
                    ("skipped", (sweep.skipped_unverified as u64).into()),
                    ("backups", (sweep.corrupt_backups as u64).into()),
                ]
            )
        );
        if let Some(last_launch) = last_launch {
            println!(
                "{}",
                ctx.lang.t_args(
                    "doctor-launch",
                    &[
                        (
                            "first",
                            last_launch
                                .first_frame_ms
                                .map_or("—".into(), |v| format!("{v:.2}"))
                                .into()
                        ),
                        (
                            "refresh",
                            last_launch
                                .refresh_ms
                                .map_or("—".into(), |v| format!("{v:.2}"))
                                .into()
                        ),
                        (
                            "rss",
                            last_launch
                                .rss_idle_mb
                                .map_or("—".into(), |v| format!("{v:.2}"))
                                .into()
                        ),
                    ]
                )
            );
            if last_launch.preview_first_max_ms.is_some()
                || last_launch.preview_cached_max_ms.is_some()
            {
                let ms = |value: Option<f64>| value.map_or("—".into(), |v| format!("{v:.2}"));
                println!(
                    "{}",
                    ctx.lang.t_args(
                        "doctor-preview",
                        &[
                            ("first", ms(last_launch.preview_first_max_ms).into()),
                            (
                                "bytes",
                                last_launch
                                    .preview_first_bytes
                                    .map_or("—".into(), |v| v.to_string())
                                    .into()
                            ),
                            ("cached", ms(last_launch.preview_cached_max_ms).into()),
                        ]
                    )
                );
            }
            if let Some(frame) = last_launch.animation_frame_max_ms {
                println!(
                    "{}",
                    ctx.lang
                        .t_args("doctor-picker", &[("frame", format!("{frame:.2}").into())])
                );
            }
        }
    }
    let problems = !ctx.config.warnings.is_empty()
        || !colors.is_empty()
        || !skills.is_empty()
        || reports.iter().any(|a| a.warnings > 0)
        || !reports.iter().any(|a| a.installed);
    ExitCode::from(u8::from(problems))
}
