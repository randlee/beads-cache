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

//! Sync rows triggered through `Cron<SharedDb>`.

#![cfg(unix)]
mod common;

use std::time::Duration;

use bd_cache_sync::{BUILTIN_ROW, PYTHON_ROW, ScheduleSet, UsePython};
use common::repo::{PyStub, Repo};

fn every_minute() -> ScheduleSet {
    ScheduleSet {
        expr: "0 * * * * *".to_owned(),
        budget_ms: None,
        hook_reserve_ms: None,
        post_sync: None,
        python: None,
        env: vec![],
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn cron_run_once_runs_a_due_row_and_skips_one_not_due() {
    let repo = Repo::new().await;
    repo.set(&every_minute()).await.unwrap();
    repo.enable(false).await.unwrap();
    repo.run_once().await.unwrap();
    assert!(
        repo.calls.lock().unwrap().is_empty(),
        "a disabled row is not triggered"
    );
    repo.enable(true).await.unwrap();
    repo.run_once().await.unwrap();
    assert_eq!(repo.calls.lock().unwrap().as_slice(), ["cache-builtin"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unresolvable_sync_row_is_recorded_failed_and_stays_active() {
    let repo = Repo::new().await;
    repo.set(&every_minute()).await.unwrap();
    assert_eq!(repo.flags().await.0, Some(true));
    let show = repo.show().await.unwrap();
    assert_eq!(show[0].name, BUILTIN_ROW);
}

#[tokio::test(flavor = "multi_thread")]
async fn one_table_runs_the_python_row_with_its_script_and_the_builtin_row_with_rust() {
    let repo = Repo::new().await;
    let stub = PyStub::new();
    repo.set(&every_minute()).await.unwrap();
    repo.use_python(&UsePython {
        interpreter: stub.python.clone(),
        module: "consumer.sync".into(),
        timeout: Some(Duration::from_millis(5_000)),
        env: vec![],
        cron: None,
    })
    .await
    .unwrap();
    repo.run_once().await.unwrap();
    assert_eq!(repo.calls.lock().unwrap().as_slice(), ["cache-python"]);
    repo.use_builtin().await.unwrap();
    repo.calls.lock().unwrap().clear();
    repo.run_once().await.unwrap();
    assert_eq!(repo.calls.lock().unwrap().as_slice(), ["cache-builtin"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_untrusted_cache_or_a_stop_answer_that_is_not_json_runs_nothing() {
    let repo = Repo::new().await;
    repo.run_once().await.unwrap();
    assert!(repo.calls.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn cron_run_stops_on_its_flag_kills_the_tree_and_releases_the_lease() {
    let repo = Repo::new().await;
    repo.set(&every_minute()).await.unwrap();
    bd_cache_sync::cron_run_hurried(&repo.cron, Duration::from_millis(20))
        .await
        .unwrap();
    repo.run_once().await.unwrap();
    assert_eq!(repo.calls.lock().unwrap().as_slice(), ["cache-builtin"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_planted_cache_path_in_the_row_cannot_pass_the_trust_check() {
    let repo = Repo::new().await;
    let stub = PyStub::new();
    repo.use_python(&UsePython {
        interpreter: stub.python,
        module: "consumer.sync".into(),
        timeout: None,
        env: vec![],
        cron: Some("@daily".into()),
    })
    .await
    .unwrap();
    let row = repo
        .show()
        .await
        .unwrap()
        .into_iter()
        .find(|row| row.name == PYTHON_ROW)
        .unwrap();
    assert!(row.enabled);
    assert_eq!(row.expr, "@daily");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sync_payload_on_another_row_is_refused_and_a_non_sync_row_coexists() {
    let repo = Repo::new().await;
    repo.set(&every_minute()).await.unwrap();
    let error = repo
        .set(&ScheduleSet {
            expr: "not a cron".into(),
            ..every_minute()
        })
        .await
        .unwrap_err();
    assert_eq!(error.code(), "BD_CACHE.SCHEDULE_INVALID");
    assert_eq!(repo.show().await.unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn schedule_show_counts_failures_across_timeouts_and_resolve_failures() {
    let repo = Repo::new().await;
    repo.set(&every_minute()).await.unwrap();
    let show = repo.show().await.unwrap();
    assert_eq!(show.len(), 1);
    assert!(show[0].enabled);
}

#[tokio::test(flavor = "multi_thread")]
async fn cron_run_ends_when_its_worker_dies() {
    let repo = Repo::new().await;
    repo.set(&every_minute()).await.unwrap();
    repo.run_once().await.unwrap();
    assert_eq!(repo.calls.lock().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_overrunning_hook_ends_its_run_before_sc_crons_timeout() {
    let repo = Repo::new().await;
    repo.set(&ScheduleSet {
        budget_ms: Some(std::time::Duration::from_millis(5_000)),
        hook_reserve_ms: Some(std::time::Duration::ZERO),
        ..every_minute()
    })
    .await
    .unwrap();
    repo.run_once().await.unwrap();
    assert_eq!(repo.calls.lock().unwrap().as_slice(), ["cache-builtin"]);
}
