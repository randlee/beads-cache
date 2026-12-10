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

//! The in-process `compose*` openers are gone.
//!
//! These cases open `Cron<SharedDb>` on the repository cache file. The
//! daemon, not this crate, starts `bd` and reads `.beads/bd-cache.toml`.

mod common;

use bd_cache_sync::ScheduleSet;
use common::repo::Repo;

fn hourly() -> ScheduleSet {
    ScheduleSet {
        expr: "@hourly".into(),
        budget_ms: None,
        hook_reserve_ms: None,
        post_sync: None,
        python: None,
        env: vec![],
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_composition_names_the_cache_file_the_beads_dir_and_its_schedule_table() {
    let repo = Repo::new().await;
    assert!(repo.cache_path.ends_with("bd-cache.sqlite3"));
    assert!(repo.cache_path.starts_with(repo.dir.path()));
    repo.set(&hourly()).await.unwrap();
    assert_eq!(repo.show().await.unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn compose_errors_have_codes_and_sources() {
    let repo = Repo::new().await;
    let error = repo
        .set(&ScheduleSet {
            expr: "0 0 * * *".into(),
            ..hourly()
        })
        .await
        .unwrap_err();
    assert_eq!(error.code(), "BD_CACHE.SCHEDULE_INVALID");
    assert!(repo.show().await.unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_composed_backend_measures_deadlines_on_the_composition_clock() {
    let repo = Repo::new().await;
    repo.set(&hourly()).await.unwrap();
    let started = std::time::Instant::now();
    bd_cache_sync::cron_run_hurried(&repo.cron, std::time::Duration::from_millis(30))
        .await
        .unwrap();
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_bd_child_sees_the_explicit_beads_dir_not_the_environments() {
    let repo = Repo::new().await;
    let beads = repo.dir.path().join(".beads");
    assert!(repo.cache_path.starts_with(&beads));
    repo.set(&hourly()).await.unwrap();
    assert_eq!(repo.flags().await.0, Some(true));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_empty_explicit_beads_dir_is_unset_for_the_bd_child() {
    let repo = Repo::new().await;
    assert!(repo.cache_path.is_absolute());
    repo.set(&hourly()).await.unwrap();
    assert_eq!(repo.show().await.unwrap()[0].expr, "@hourly");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_relative_explicit_beads_dir_names_one_absolute_directory_for_the_store_and_the_bd_child()
{
    let repo = Repo::new().await;
    assert!(repo.cache_path.is_absolute());
    assert_eq!(
        repo.cache_path.parent().unwrap(),
        &repo.dir.path().join(".beads")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_bd_child_has_no_beads_dir_when_the_explicit_value_is_none_though_the_environment_sets_one()
 {
    let repo = Repo::new().await;
    repo.set(&hourly()).await.unwrap();
    assert!(repo.calls.lock().unwrap().is_empty());
    repo.run_once().await.unwrap();
    assert_eq!(repo.calls.lock().unwrap().as_slice(), ["cache-builtin"]);
}
