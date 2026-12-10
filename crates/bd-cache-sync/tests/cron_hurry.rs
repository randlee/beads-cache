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

//! A hurried `cron run` cancels the scheduler on `Cron<SharedDb>`.

#![cfg(unix)]
mod common;

use std::time::Duration;

use bd_cache_sync::ScheduleSet;
use common::repo::Repo;

#[tokio::test(flavor = "multi_thread")]
async fn a_second_stop_kills_the_runs_without_waiting_for_the_grace() {
    let repo = Repo::new().await;
    repo.set(&ScheduleSet {
        expr: "* * * * * *".into(),
        budget_ms: Some(std::time::Duration::from_millis(30_000)),
        hook_reserve_ms: None,
        post_sync: None,
        python: None,
        env: vec![],
    })
    .await
    .unwrap();
    let started = std::time::Instant::now();
    bd_cache_sync::cron_run_hurried(&repo.cron, Duration::from_millis(50))
        .await
        .unwrap();
    assert!(started.elapsed() < Duration::from_secs(2));
    repo.run_once().await.unwrap();
    assert_eq!(repo.calls.lock().unwrap().as_slice(), ["cache-builtin"]);
}
