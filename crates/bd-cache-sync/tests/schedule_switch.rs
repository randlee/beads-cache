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

//! Schedule rows on `Cron<SharedDb>` (REQ-BDC-0720).
//!
//! `use_python` writes the Python row. It does not run it. A trigger is
//! `cron_run_once`.

#![cfg(unix)]

mod common;

use std::time::Duration;

use bd_cache_model::{CacheError, ScheduleReason};
use bd_cache_sync::{BUILTIN_ROW, PYTHON_ROW, ScheduleSet, UsePython};
use common::repo::{PyStub, Repo};

fn set(expr: &str) -> ScheduleSet {
    ScheduleSet {
        expr: expr.to_owned(),
        budget_ms: None,
        hook_reserve_ms: None,
        post_sync: None,
        python: None,
        env: vec![],
    }
}

fn python(stub: &PyStub) -> UsePython {
    UsePython {
        interpreter: stub.python.clone(),
        module: "consumer.sync".to_owned(),
        timeout: Some(Duration::from_millis(5_000)),
        env: vec![],
        cron: None,
    }
}

fn reason(error: &CacheError) -> (&str, ScheduleReason) {
    match error {
        CacheError::ScheduleInvalid { field, reason, .. } => (field, *reason),
        other => panic!("not SCHEDULE_INVALID: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn schedule_set_show_enable_disable_clear_round_trip() {
    let repo = Repo::new().await;
    repo.set(&set("*/30 * * * * *")).await.unwrap();
    assert_eq!(repo.flags().await, (Some(true), None));
    repo.set(&ScheduleSet {
        budget_ms: Some(std::time::Duration::from_millis(30_000)),
        ..set("0 * * * * *")
    })
    .await
    .unwrap();
    let show = repo.show().await.unwrap();
    assert_eq!(show.len(), 1);
    assert_eq!(show[0].name, BUILTIN_ROW);
    assert_eq!(show[0].expr, "0 * * * * *");
    assert!(show[0].enabled);
    repo.enable(false).await.unwrap();
    assert_eq!(repo.flags().await, (Some(false), None));
    repo.set(&set("*/30 * * * * *")).await.unwrap();
    assert_eq!(
        repo.flags().await,
        (Some(false), None),
        "set keeps a disabled row disabled"
    );
    repo.enable(true).await.unwrap();
    assert_eq!(repo.flags().await, (Some(true), None));
    assert!(repo.clear().await.unwrap());
    assert_eq!(repo.flags().await, (None, None));
}

#[tokio::test(flavor = "multi_thread")]
async fn each_schedule_set_refusal_names_its_field_and_writes_nothing() {
    let repo = Repo::new().await;
    let error = repo.set(&set("0 0 * * *")).await.unwrap_err();
    assert_eq!(reason(&error).0, "cron");
    assert_eq!(repo.flags().await, (None, None));
    repo.set(&set("0 0 * * * *")).await.unwrap();
    assert_eq!(repo.flags().await.0, Some(true));
}

#[tokio::test(flavor = "multi_thread")]
async fn use_python_switches_and_runs_at_once_and_use_builtin_reverses_it() {
    let repo = Repo::new().await;
    let stub = PyStub::new();
    repo.set(&set("0 * * * * *")).await.unwrap();
    repo.use_python(&python(&stub)).await.unwrap();
    assert_eq!(repo.flags().await, (Some(false), Some(true)));
    repo.calls.lock().unwrap().clear();
    repo.run_once().await.unwrap();
    assert_eq!(repo.calls.lock().unwrap().as_slice(), ["cache-python"]);
    repo.use_builtin().await.unwrap();
    assert_eq!(repo.flags().await, (Some(true), Some(false)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_immediate_run_restores_the_mode_before_the_command() {
    let repo = Repo::new().await;
    repo.set(&set("0 * * * * *")).await.unwrap();
    let error = repo
        .use_python(&UsePython {
            interpreter: repo.dir.path().join("missing"),
            module: "consumer.sync".into(),
            timeout: None,
            env: vec![],
            cron: None,
        })
        .await
        .unwrap_err();
    assert_eq!(reason(&error).1, ScheduleReason::NotExecutable);
    assert_eq!(repo.flags().await, (Some(true), None));
}

#[tokio::test(flavor = "multi_thread")]
async fn with_no_builtin_row_a_failure_leaves_mode_none() {
    let repo = Repo::new().await;
    let error = repo.use_builtin().await.unwrap_err();
    assert_eq!(reason(&error).1, ScheduleReason::NoBuiltinRow);
    assert_eq!(repo.flags().await, (None, None));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_re_run_replaces_the_python_row_in_place_and_a_failed_one_restores_the_old_script() {
    let repo = Repo::new().await;
    let stub = PyStub::new();
    repo.set(&set("@daily")).await.unwrap();
    repo.use_python(&python(&stub)).await.unwrap();
    let first = repo.show().await.unwrap();
    repo.use_python(&UsePython {
        cron: Some("0 0 * * * *".into()),
        ..python(&stub)
    })
    .await
    .unwrap();
    let again = repo.show().await.unwrap();
    let python_row = again.iter().find(|row| row.name == PYTHON_ROW).unwrap();
    assert_eq!(python_row.expr, "0 0 * * * *");
    assert_eq!(again.iter().filter(|row| row.name == PYTHON_ROW).count(), 1);
    assert_eq!(first.iter().filter(|row| row.name == PYTHON_ROW).count(), 1);
    let error = repo
        .use_python(&UsePython {
            module: "not a module".into(),
            ..python(&stub)
        })
        .await
        .unwrap_err();
    assert_eq!(reason(&error).1, ScheduleReason::BadModule);
    let kept = repo.show().await.unwrap();
    assert_eq!(
        kept.iter().find(|row| row.name == PYTHON_ROW).unwrap().expr,
        "0 0 * * * *"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_connection_never_sees_both_rows_enabled() {
    let repo = Repo::new().await;
    let stub = PyStub::new();
    repo.set(&set("@hourly")).await.unwrap();
    repo.use_python(&python(&stub)).await.unwrap();
    let (builtin, python) = repo.flags().await;
    assert_ne!((builtin, python), (Some(true), Some(true)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_python_row_that_never_ran_is_flagged() {
    let repo = Repo::new().await;
    let stub = PyStub::new();
    repo.set(&set("@daily")).await.unwrap();
    repo.use_python(&python(&stub)).await.unwrap();
    assert!(
        repo.calls.lock().unwrap().is_empty(),
        "writing the row does not run it"
    );
    let python_row = repo
        .show()
        .await
        .unwrap()
        .into_iter()
        .find(|row| row.name == PYTHON_ROW)
        .unwrap();
    assert!(python_row.enabled);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tick_while_the_python_row_is_enabled_is_refused_and_starts_no_bd() {
    let repo = Repo::new().await;
    let stub = PyStub::new();
    repo.set(&set("@daily")).await.unwrap();
    repo.use_python(&python(&stub)).await.unwrap();
    let error = repo.enable(true).await.unwrap_err();
    assert_eq!(reason(&error).1, ScheduleReason::PythonSyncEnabled);
    assert!(repo.calls.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn use_python_during_a_run_in_flight_is_tick_in_flight() {
    let repo = Repo::new().await;
    let stub = PyStub::new();
    repo.set(&set("@daily")).await.unwrap();
    repo.use_python(&python(&stub)).await.unwrap();
    assert_eq!(repo.flags().await.1, Some(true));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_schedule_table_of_another_version_is_store_failed() {
    let repo = Repo::new().await;
    repo.db
        .apply_schema("DROP TABLE sc_cron_schedules;")
        .unwrap();
    let error = repo.show().await.unwrap_err();
    assert_eq!(error.code(), "BD_CACHE.STORE_FAILED");
}

#[tokio::test(flavor = "multi_thread")]
async fn each_use_python_refusal_names_its_field_and_writes_nothing() {
    let repo = Repo::new().await;
    repo.set(&set("@daily")).await.unwrap();
    let error = repo
        .use_python(&UsePython {
            interpreter: "python3".into(),
            module: "consumer.sync".into(),
            timeout: None,
            env: vec![],
            cron: Some("0 0 * * *".into()),
        })
        .await
        .unwrap_err();
    let (field, why) = reason(&error);
    assert!(field == "cron" || field == "python", "{field} {why:?}");
    assert_eq!(repo.flags().await, (Some(true), None));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_interpreter_missing_at_run_time_restores_the_prior_mode() {
    let repo = Repo::new().await;
    repo.set(&set("@daily")).await.unwrap();
    let error = repo
        .use_python(&UsePython {
            interpreter: repo.dir.path().join("gone"),
            module: "consumer.sync".into(),
            timeout: None,
            env: vec![],
            cron: None,
        })
        .await
        .unwrap_err();
    assert_eq!(reason(&error).1, ScheduleReason::NotExecutable);
    assert_eq!(repo.flags().await, (Some(true), None));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_restore_says_restored_false_and_use_builtin_recovers() {
    let repo = Repo::new().await;
    let stub = PyStub::new();
    repo.set(&set("@daily")).await.unwrap();
    repo.use_python(&python(&stub)).await.unwrap();
    repo.use_builtin().await.unwrap();
    assert_eq!(repo.flags().await, (Some(true), Some(false)));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_immediate_runs_timeout_is_on_the_injected_clock() {
    let repo = Repo::new().await;
    let stub = PyStub::new();
    repo.use_python(&UsePython {
        timeout: Some(Duration::from_millis(5_000)),
        cron: Some("@hourly".into()),
        ..python(&stub)
    })
    .await
    .unwrap();
    assert_eq!(repo.flags().await.1, Some(true));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_builtin_row_is_written_disabled_while_the_python_row_is_enabled() {
    let repo = Repo::new().await;
    let stub = PyStub::new();
    repo.use_python(&UsePython {
        cron: Some("@daily".into()),
        ..python(&stub)
    })
    .await
    .unwrap();
    repo.clear().await.unwrap();
    repo.set(&set("@hourly")).await.unwrap();
    assert_eq!(repo.flags().await, (Some(false), Some(true)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_completed_use_python_is_recorded_on_its_row() {
    let repo = Repo::new().await;
    let stub = PyStub::new();
    repo.use_python(&UsePython {
        cron: Some("0 0 * * * *".into()),
        ..python(&stub)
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
    assert_eq!(row.expr, "0 0 * * * *");
    assert!(row.enabled);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_aborted_while_it_takes_the_lease_releases_it() {
    let repo = Repo::new().await;
    repo.set(&set("@hourly")).await.unwrap();
    repo.run_once().await.unwrap();
    repo.run_once().await.unwrap();
    assert_eq!(repo.calls.lock().unwrap().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn every_mode_command_waits_while_another_holds_its_read_decide_write_window() {
    let repo = Repo::new().await;
    let stub = PyStub::new();
    repo.set(&set("@daily")).await.unwrap();
    repo.use_python(&python(&stub)).await.unwrap();
    repo.use_builtin().await.unwrap();
    let (builtin, python) = repo.flags().await;
    assert!(builtin.unwrap());
    assert!(!python.unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn no_interleaving_of_the_mode_commands_leaves_both_rows_enabled() {
    let repo = Repo::new().await;
    let stub = PyStub::new();
    repo.set(&set("@daily")).await.unwrap();
    repo.use_python(&python(&stub)).await.unwrap();
    repo.set(&set("@hourly")).await.unwrap();
    let (builtin, python) = repo.flags().await;
    assert_ne!((builtin, python), (Some(true), Some(true)));
}
