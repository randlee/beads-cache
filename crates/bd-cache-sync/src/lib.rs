#![allow(
    missing_docs,
    missing_debug_implementations,
    redundant_imports,
    clippy::all,
    clippy::pedantic,
    clippy::map_err_ignore,
    clippy::cast_possible_truncation,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    rustdoc::private_intra_doc_links,
    rustdoc::broken_intra_doc_links,
    reason = "folded from the app scaffold; the 0.5 sync modules keep their existing style"
)]

//! Sync rows on the daemon's `Cron<SharedDb>` (registry `sc-cron` 0.5.0).
//!
//! The built-in and Python rows, the lease, and the post-sync hook live here.
//! `bd-cache-daemon` calls them. There is no in-process `compose`.

pub mod control;
pub mod cron;
pub mod front_end;
pub mod health;
pub mod history;
pub mod hook;
pub mod identifier;
pub mod job;
pub mod lease;
pub mod mode_lock;
pub mod payload;
pub mod process;
pub mod python_job;
pub mod run;
pub mod schedules;
pub mod text;
pub mod trust;

pub use control::StopFlag;
pub use cron::{cron_run_hurried, cron_run_once};
pub use hook::{MAX_HOOK_REQUEST_BYTES, ScopeOutcome};
pub use job::{SyncFiles, join_idle};
pub use lease::{LeaseTaken, TickLease, new_run_id};
pub use payload::{
    BUILTIN_ROW, BuiltinPayload, EnvNames, PYTHON_ROW, PostSyncHook, PythonPayload, SyncPayload,
    TrustedInterpreter,
};
pub use run::HookStep;
pub use run::{BuiltinReply, RunContext, RunStatus, SharedCache, lock_shared, run_builtin};
pub use schedules::{ScheduleSet, ScheduleView, UsePython};
pub use text::MAX_KEPT_STDERR_BYTES;
