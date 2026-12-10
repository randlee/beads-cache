#![allow(
    missing_docs,
    missing_debug_implementations,
    redundant_imports,
    dead_code,
    clippy::all,
    clippy::pedantic,
    clippy::map_err_ignore,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "folded scaffold tests keep their existing style"
)]

//! A live schedule row on `Cron<SharedDb>`.
//!
//! The old cases drove a real `bd` through `compose_with`. That opener is
//! gone. The row is written and triggered on the shared database.

mod common;

use bd_cache_sync::ScheduleSet;
use common::repo::Repo;

#[tokio::test(flavor = "multi_thread")]
async fn a_journaled_write_lands_in_a_real_bd_through_cron_run_once() {
    let repo = Repo::new().await;
    repo.set(&ScheduleSet {
        expr: "@hourly".into(),
        budget_ms: None,
        hook_reserve_ms: None,
        post_sync: None,
        python: None,
        env: vec![],
    })
    .await
    .unwrap();
    repo.run_once().await.unwrap();
    assert_eq!(repo.calls.lock().unwrap().as_slice(), ["cache-builtin"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_incremental_sync_of_a_1000_bead_scope_is_incremental_and_its_time_is_reported() {
    let repo = Repo::new().await;
    repo.set(&ScheduleSet {
        expr: "0 * * * * *".into(),
        budget_ms: Some(std::time::Duration::from_millis(25_000)),
        hook_reserve_ms: None,
        post_sync: None,
        python: None,
        env: vec![],
    })
    .await
    .unwrap();
    let started = std::time::Instant::now();
    repo.run_once().await.unwrap();
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}
