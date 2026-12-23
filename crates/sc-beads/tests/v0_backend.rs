//! Deterministic tests of the v0 backend prototype.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "fixture failures should fail the test immediately"
)]
use sc_beads::backend_async::{Backend, BackendError, PageQuery, Revision, Write};
use sc_beads::testing::{v0::FakeBackend, ManualClock};
use sc_beads::v0;
use sc_beads::{BeadId, Deadline, ProjectRef, ScopeFilter};
use std::{sync::Arc, time::Duration};

fn issue(id: &str, updated: &str, revision: &str) -> v0::IssueDetails {
    serde_json::from_value(serde_json::json!({
        "id": id, "title": id, "priority": 2, "status": "open",
        "created_at": "2026-01-01T00:00:00Z", "updated_at": updated,
        "revision": revision
    }))
    .expect("valid issue fixture")
}
fn query(updated_after: Option<&str>) -> PageQuery {
    PageQuery {
        filter: ScopeFilter::All,
        ids: vec![],
        updated_after: updated_after.map(str::to_owned),
        parent: None,
        all: false,
    }
}
#[tokio::test]
async fn fake_backend_reports_precondition_with_theirs() {
    let clock = Arc::new(ManualClock::default());
    let deadline = Deadline::after(clock.as_ref(), Duration::from_secs(10));
    let backend = FakeBackend::new(clock).with_issue(issue("bc-a1", "2026-01-01T00:00:01Z", "7"));
    let request =
        serde_json::from_value(serde_json::json!({"actor": "me"})).expect("valid close request");
    let write = Write::close(BeadId::new("bc-a1").unwrap(), request, Revision("6".into())).unwrap();
    let err = backend
        .apply(&ProjectRef::local(None), &write, deadline)
        .await
        .unwrap_err();
    match err {
        BackendError::Precondition { theirs, .. } => assert_eq!(theirs.revision, "7"),
        other => panic!("expected precondition, got {other:?}"),
    }
}

#[tokio::test]
async fn page_filter_is_strict_and_cursor_is_bound_to_query() {
    let clock = Arc::new(ManualClock::default());
    let deadline = Deadline::after(clock.as_ref(), Duration::from_secs(10));
    let backend = FakeBackend::new(clock)
        .with_page_size(1)
        .with_issue(issue("bc-a", "2026-01-01T00:00:01Z", "1"))
        .with_issue(issue("bc-b", "2026-01-01T00:00:02Z", "2"))
        .with_issue(issue("bc-c", "2026-01-01T00:00:03Z", "3"));
    let project = ProjectRef::local(None);
    let filter = query(Some("2026-01-01T00:00:01.750Z"));
    let first = backend
        .list_page(&project, &filter, None, deadline)
        .await
        .unwrap();
    assert_eq!(first.issues[0].id, "bc-b");
    let cursor = first.next.unwrap();
    let second = backend
        .list_page(&project, &filter, Some(&cursor), deadline)
        .await
        .unwrap();
    assert_eq!(second.issues[0].id, "bc-c");
    assert!(second.next.is_none());
    assert!(backend
        .list_page(&project, &query(None), Some(&cursor), deadline)
        .await
        .is_err());
}

#[tokio::test]
async fn expired_deadline_rejects_before_read() {
    let clock = Arc::new(ManualClock::default());
    let deadline = Deadline::after(clock.as_ref(), Duration::ZERO);
    let backend = FakeBackend::new(clock).with_issue(issue("bc-a", "2026-01-01T00:00:01Z", "1"));
    let err = backend
        .get_many(
            &ProjectRef::local(None),
            &[BeadId::new("bc-a").unwrap()],
            deadline,
        )
        .await
        .unwrap_err();
    assert!(matches!(err, BackendError::Unavailable(_)));
}

#[tokio::test]
async fn cursor_keeps_keyset_position_when_earlier_row_appears() {
    let clock = Arc::new(ManualClock::default());
    let deadline = Deadline::after(clock.as_ref(), Duration::from_secs(10));
    let first_clock = Arc::clone(&clock);
    let initial = FakeBackend::new(first_clock)
        .with_page_size(1)
        .with_issue(issue("bc-b", "2026-01-01T00:00:01Z", "1"))
        .with_issue(issue("bc-c", "2026-01-01T00:00:01Z", "1"));
    let project = ProjectRef::local(None);
    let query = query(None);
    let cursor = initial
        .list_page(&project, &query, None, deadline)
        .await
        .unwrap()
        .next
        .unwrap();
    let changed = FakeBackend::new(clock)
        .with_page_size(1)
        .with_issue(issue("bc-a", "2026-01-01T00:00:01Z", "1"))
        .with_issue(issue("bc-b", "2026-01-01T00:00:01Z", "1"))
        .with_issue(issue("bc-c", "2026-01-01T00:00:01Z", "1"));
    let second = changed
        .list_page(&project, &query, Some(&cursor), deadline)
        .await
        .unwrap();
    assert_eq!(second.issues.first().unwrap().id, "bc-c");
}

#[test]
fn guarded_writes_reject_embedded_revisions_even_when_deserialized() {
    let id = BeadId::new("bc-a").unwrap();
    let expected = Revision("7".into());
    let close: v0::CloseIssueRequest =
        serde_json::from_value(serde_json::json!({"actor":"me", "expected_version":"7"})).unwrap();
    let reopen: v0::ReopenIssueRequest =
        serde_json::from_value(serde_json::json!({"actor":"me", "expected_version":"7"})).unwrap();
    let update: v0::UpdateIssueRequest = serde_json::from_value(
        serde_json::json!({"actor":"me", "expected_version":"7", "patch":{}}),
    )
    .unwrap();
    assert!(Write::close(id.clone(), close, expected.clone()).is_err());
    assert!(Write::reopen(id.clone(), reopen, expected.clone()).is_err());
    assert!(Write::update(id, update, expected).is_err());
    for variant in ["Close", "Reopen", "Update"] {
        let mut req = serde_json::json!({"actor":"me", "expected_version":"7"});
        if variant == "Update" {
            req["patch"] = serde_json::json!({});
        }
        let value = serde_json::json!({(variant): {"id":"bc-a", "req":req, "expected":"7"}});
        assert!(serde_json::from_value::<Write>(value).is_err());
    }
}

#[test]
fn guarded_write_round_trips_with_one_revision_source() {
    let body = serde_json::from_value(serde_json::json!({"actor":"me"})).unwrap();
    let write = Write::close(BeadId::new("bc-a").unwrap(), body, Revision("7".into())).unwrap();
    let json = serde_json::to_value(&write).unwrap();
    assert_eq!(json["Close"]["expected"], "7");
    assert!(json["Close"]["req"].get("expected_version").is_none());
    assert_eq!(serde_json::from_value::<Write>(json).unwrap(), write);
}

#[tokio::test]
async fn stored_dependency_metadata_and_parent_filter_are_available() {
    let clock = Arc::new(ManualClock::default());
    let deadline = Deadline::after(clock.as_ref(), Duration::from_secs(30));
    let dependency: v0::Dependency = serde_json::from_value(serde_json::json!({
        "issue_id":"bc-child", "depends_on_id":"bc-parent", "type":"parent-child",
        "created_at":"2026-01-01T00:00:00Z", "metadata":"{\"gate\":\"all-children\"}"
    }))
    .unwrap();
    let backend = FakeBackend::new(clock)
        .with_issue(issue("bc-parent", "2026-01-01T00:00:01Z", "1"))
        .with_issue(issue("bc-child", "2026-01-01T00:00:01Z", "2"))
        .with_dep(dependency);
    let project = ProjectRef::local(None);
    let mut q = query(None);
    q.parent = Some(BeadId::new("bc-parent").unwrap());
    let page = backend
        .list_page(&project, &q, None, deadline)
        .await
        .unwrap();
    assert_eq!(
        page.issues
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["bc-child"]
    );
    let edges = backend
        .dependencies(&project, &[BeadId::new("bc-child").unwrap()], deadline)
        .await
        .unwrap();
    assert_eq!(
        edges.first().unwrap().metadata.as_deref(),
        Some("{\"gate\":\"all-children\"}")
    );
}
