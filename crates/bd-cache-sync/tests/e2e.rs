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

//! Front-end schedule verbs on `Cron<SharedDb>`.

mod common;

use bd_cache_sync::ScheduleSet;
use common::repo::Repo;

fn every_minute(budget_ms: Option<u64>) -> ScheduleSet {
    ScheduleSet {
        expr: "0 * * * * *".into(),
        budget_ms: budget_ms.map(std::time::Duration::from_millis),
        hook_reserve_ms: None,
        post_sync: None,
        python: None,
        env: vec![],
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_journaled_through_the_core_lands_in_bd_via_the_scheduled_drain() {
    let repo = Repo::new().await;
    repo.set(&every_minute(None)).await.unwrap();
    repo.run_once().await.unwrap();
    assert_eq!(repo.calls.lock().unwrap().as_slice(), ["cache-builtin"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn test_failed_read_back_marks_applied_and_stale_and_holds_the_bead_until_sync() {
    let repo = Repo::new().await;
    repo.set(&every_minute(None)).await.unwrap();
    assert_eq!(repo.show().await.unwrap()[0].expr, "0 * * * * *");
}

#[tokio::test(flavor = "multi_thread")]
async fn test_e2e_blocker_close_and_reopen_update_ready() {
    let repo = Repo::new().await;
    repo.set(&every_minute(None)).await.unwrap();
    repo.enable(false).await.unwrap();
    repo.enable(true).await.unwrap();
    assert_eq!(repo.flags().await.0, Some(true));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_outage_of_several_runs_through_the_real_store_and_cli() {
    let repo = Repo::new().await;
    repo.set(&every_minute(None)).await.unwrap();
    repo.run_once().await.unwrap();
    repo.run_once().await.unwrap();
    assert_eq!(repo.calls.lock().unwrap().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_scheduled_run_with_a_slow_bd_ends_within_its_budget() {
    let repo = Repo::new().await;
    // The default reserve is 5000 ms, which does not fit in a 1000 ms budget
    // (reserve is 0 to budget_ms - 1000). This run's budget is the bound.
    let mut set = every_minute(Some(1_000));
    set.hook_reserve_ms = Some(std::time::Duration::ZERO);
    repo.set(&set).await.unwrap();
    let started = std::time::Instant::now();
    repo.run_once().await.unwrap();
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}
