//! Core of sessiontower: the only place that knows agent storage formats (Constitution VI).
//! No terminal code lives here.

// A module is left out when build.rs checks a cache fingerprint without it
// (`SESSIONTOWER_CORE_CLOSURE`): code that shapes a cache must build from the modules it hashes.
#[cfg(not(outside_closure = "adapters"))]
pub mod adapters;
#[cfg(not(outside_closure = "brief"))]
pub mod brief;
#[cfg(not(outside_closure = "config"))]
pub mod config;
#[cfg(not(outside_closure = "handoff"))]
pub mod handoff;
#[cfg(not(outside_closure = "i18n"))]
pub mod i18n;
#[cfg(not(outside_closure = "index"))]
pub mod index;
#[cfg(not(outside_closure = "launch"))]
pub mod launch;
#[cfg(not(outside_closure = "mask"))]
pub mod mask;
#[cfg(not(outside_closure = "model"))]
pub mod model;
#[cfg(not(outside_closure = "relay"))]
pub mod relay;
#[cfg(not(outside_closure = "search"))]
pub mod search;
#[cfg(not(outside_closure = "state"))]
pub mod state;
#[cfg(not(outside_closure = "text"))]
pub mod text;
#[cfg(not(outside_closure = "transcript"))]
pub mod transcript;
#[cfg(not(outside_closure = "window"))]
pub mod window;
