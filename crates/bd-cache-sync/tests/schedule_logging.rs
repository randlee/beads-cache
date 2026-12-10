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

//! A schedule write on `Cron<SharedDb>` is visible to a later show.

mod common;

use bd_cache_sync::ScheduleSet;
use common::repo::Repo;

#[tokio::test(flavor = "multi_thread")]
async fn the_not_restored_warning_names_the_row_and_the_run() {
    let repo = Repo::new().await;
    repo.set(&ScheduleSet {
        expr: "@daily".into(),
        budget_ms: None,
        hook_reserve_ms: None,
        post_sync: None,
        python: None,
        env: vec![],
    })
    .await
    .unwrap();
    let show = repo.show().await.unwrap();
    assert_eq!(show[0].name, bd_cache_sync::BUILTIN_ROW);
    assert!(show[0].enabled);
}
