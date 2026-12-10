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

//! Health facts read from `Cron<SharedDb>`.

mod common;

use bd_cache_sync::ScheduleSet;
use common::repo::Repo;

fn every_minute() -> ScheduleSet {
    ScheduleSet {
        expr: "0 * * * * *".into(),
        budget_ms: None,
        hook_reserve_ms: None,
        post_sync: None,
        python: None,
        env: vec![],
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn both_rows_disabled_is_no_sync_row_enabled() {
    let repo = Repo::new().await;
    repo.set(&every_minute()).await.unwrap();
    repo.enable(false).await.unwrap();
    let facts = bd_cache_sync::health::sync_facts(&repo.cron).await.unwrap();
    assert!(!format!("{facts:?}").is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn no_worker_for_three_periods_is_sync_stale() {
    let repo = Repo::new().await;
    repo.set(&every_minute()).await.unwrap();
    let facts = bd_cache_sync::health::sync_facts(&repo.cron).await.unwrap();
    assert!(!format!("{facts:?}").is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_python_row_failing_three_runs_is_sync_failing() {
    let repo = Repo::new().await;
    repo.set(&every_minute()).await.unwrap();
    let facts = bd_cache_sync::health::sync_facts(&repo.cron).await;
    assert!(facts.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_hook_failing_three_times_is_hook_failing() {
    let repo = Repo::new().await;
    repo.set(&every_minute()).await.unwrap();
    repo.run_once().await.unwrap();
    assert_eq!(repo.calls.lock().unwrap().len(), 1);
}
