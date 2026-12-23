#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "controlled fixture assertions"
)]

use super::*;
use sc_beads::{Actor, testing::ManualClock};
use std::{collections::VecDeque, sync::Mutex, time::Duration};

#[derive(Default)]
struct Script {
    requests: Mutex<Vec<Request>>,
    replies: Mutex<VecDeque<Reply>>,
}

#[async_trait::async_trait]
impl Wire for Script {
    async fn send(&self, request: Request) -> Result<Reply, String> {
        self.requests.lock().unwrap().push(request);
        self.replies
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| "script exhausted".to_owned())
    }
}

fn reply(status: u16, value: &Value) -> Reply {
    Reply {
        status,
        problem: status >= 400,
        retry_after: None,
        body: serde_json::to_vec(value).unwrap(),
    }
}

fn problem(status: u16, code: &str) -> Reply {
    reply(
        status,
        &json!({"code":code,"status":status,"title":"scripted refusal","request_id":"fixture"}),
    )
}

fn fixture(
    replies: Vec<Reply>,
    pin: Option<&str>,
) -> (HttpBackend, Arc<Script>, Arc<ManualClock>, Deadline) {
    let clock = Arc::new(ManualClock::default());
    let deadline = Deadline::after(clock.as_ref(), Duration::from_secs(30));
    let mut backend = HttpBackend::new(
        Url::parse("https://bd.test/db/p").unwrap(),
        Some(SecretString::from("super-secret-token")),
        pin.map(str::to_owned),
        Arc::clone(&clock) as Arc<dyn Clock>,
    )
    .unwrap();
    let script = Arc::new(Script {
        replies: Mutex::new(replies.into()),
        ..Script::default()
    });
    backend.wire = Arc::clone(&script) as Arc<dyn Wire>;
    (backend, script, clock, deadline)
}

fn id(value: &str) -> BeadId {
    BeadId::new(value).unwrap()
}
fn project() -> ProjectRef {
    ProjectRef::local(None)
}
fn request_body(request: &Request) -> Value {
    serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap()
}
fn row(id: &str, revision: &str) -> Value {
    json!({"id":id,"title":"theirs","status":"open","priority":2,"created_at":"2026-01-01T00:00:00Z","updated_at":"2026-01-01T00:00:00Z","revision":revision})
}

#[tokio::test]
async fn collision_fetches_theirs_without_remapping_id() {
    let (backend, script, _, deadline) = fixture(
        vec![problem(409, "already_exists"), reply(200, &row("p-a", "4"))],
        Some("pinned"),
    );
    let write = Write::create(
        serde_json::from_value(json!({"actor":"me","id":"p-a","title":"ours"})).unwrap(),
    );
    match backend
        .apply(&project(), &write, deadline)
        .await
        .unwrap_err()
    {
        BackendError::Precondition { id, theirs } => {
            assert_eq!((id.as_str(), theirs.revision.as_str()), ("p-a", "4"));
        }
        error => panic!("{error:?}"),
    }
    let requests = script.requests.lock().unwrap();
    assert_eq!(
        requests
            .iter()
            .map(|r| (r.method().as_str(), r.url().path()))
            .collect::<Vec<_>>(),
        [
            ("POST", "/db/p/v0/beads/issues"),
            ("GET", "/db/p/v0/beads/issues/p-a")
        ]
    );
    assert_eq!(request_body(&requests[0])["id"], "p-a");
}

#[tokio::test]
async fn guarded_writes_send_string_versions_and_lease_writes_send_none() {
    let writes = vec![
        Write::update(
            id("p-a"),
            serde_json::from_value(json!({"actor":"me","patch":{"title":"ours"}})).unwrap(),
            Revision("18446744073709551615".into()),
        )
        .unwrap(),
        Write::close(
            id("p-a"),
            serde_json::from_value(json!({"actor":"me"})).unwrap(),
            Revision("4".into()),
        )
        .unwrap(),
        Write::reopen(
            id("p-a"),
            serde_json::from_value(json!({"actor":"me"})).unwrap(),
            Revision("5".into()),
        )
        .unwrap(),
        Write::claim(id("p-a"), Actor::new("me").unwrap()),
        Write::release(
            id("p-a"),
            serde_json::from_value(json!({"actor":"me"})).unwrap(),
        ),
        Write::heartbeat(id("p-a"), Actor::new("me").unwrap()),
    ];
    let (backend, script, _, deadline) = fixture(
        vec![
            reply(
                200,
                &json!({"issue":row("p-a","6"),"changed":true,"revision":"6"}),
            ),
            reply(
                200,
                &json!({"issue":row("p-a","6"),"already_closed":false,"open_children":0,"revision":"6"}),
            ),
            reply(
                200,
                &json!({"issue":row("p-a","6"),"already_open":false,"revision":"6"}),
            ),
            reply(
                200,
                &json!({"issue":row("p-a","6"),"already_claimed":false}),
            ),
            reply(
                200,
                &json!({"issue":row("p-a","6"),"changed":true,"revision":"6"}),
            ),
            reply(
                200,
                &json!({"id":"p-a","holder":"me","heartbeat_at":"2026-01-01T00:00:00Z","lease_expires_at":"2026-01-01T01:00:00Z","rearmed":false}),
            ),
        ],
        None,
    );
    for write in &writes {
        backend.apply(&project(), write, deadline).await.unwrap();
    }
    let requests = script.requests.lock().unwrap();
    for r in &requests[..3] {
        assert!(request_body(r)["expected_version"].is_string());
    }
    assert_eq!(
        request_body(&requests[0])["expected_version"],
        "18446744073709551615"
    );
    for r in &requests[3..] {
        assert!(request_body(r).get("expected_version").is_none());
    }
}

#[tokio::test]
async fn project_id_header_is_independent_of_legacy_project_ref() {
    for pin in [Some("expected-project"), None] {
        let (backend, script, _, deadline) =
            fixture(vec![reply(200, &json!({"has_more":false,"items":[]}))], pin);
        let query = PageQuery {
            filter: ScopeFilter::All,
            ids: vec![id("p-a"), id("p-b")],
            updated_after: None,
            all: true,
        };
        backend
            .list_page(&project(), &query, None, deadline)
            .await
            .unwrap();
        let requests = script.requests.lock().unwrap();
        let request = &requests[0];
        assert_eq!(
            request
                .headers()
                .get("Bd-Project-Id")
                .map(|v| v.to_str().unwrap()),
            pin
        );
        assert_eq!(
            request.headers()["Authorization"],
            "Bearer super-secret-token"
        );
        assert_eq!(request.headers()["Accept"], "application/json");
        assert_eq!(request.timeout(), Some(&Duration::from_secs(30)));
        let pairs = request.url().query_pairs().collect::<Vec<_>>();
        assert_eq!(
            pairs
                .iter()
                .filter(|(key, _)| key == "id")
                .map(|(_, v)| v.as_ref())
                .collect::<Vec<_>>(),
            ["p-a", "p-b"]
        );
        assert!(
            pairs
                .iter()
                .any(|(k, v)| k == "include_ephemeral" && v == "true")
        );
        assert!(!format!("{backend:?}").contains("super-secret-token"));
    }
}

#[tokio::test]
async fn batch_limits_and_dependency_metadata_are_preserved() {
    let ids = (0..1001).map(|i| id(&format!("p-{i}"))).collect::<Vec<_>>();
    let (backend, script, _, deadline) = fixture(
        vec![
            reply(200, &json!({"issues":[row("p-0","2")],"missing":[]})),
            reply(200, &json!({"issues":[row("p-1000","3")],"missing":[]})),
            reply(
                200,
                &json!({"items":[{"issue_id":"p-0","depends_on_id":"p-1","type":"blocks","created_at":"2026-01-01T00:00:00Z","metadata":"keep me"}],"missing":[]}),
            ),
            reply(200, &json!({"items":[],"missing":[]})),
        ],
        None,
    );
    let rows = backend.get_many(&project(), &ids, deadline).await.unwrap();
    assert_eq!(
        rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        ["p-0", "p-1000"]
    );
    let deps = backend
        .dependencies(&project(), &ids[..101], deadline)
        .await
        .unwrap();
    assert_eq!(deps[0].metadata.as_deref(), Some("keep me"));
    let requests = script.requests.lock().unwrap();
    assert_eq!(
        request_body(&requests[0])["ids"].as_array().unwrap().len(),
        1000
    );
    assert_eq!(request_body(&requests[1])["ids"], json!(["p-1000"]));
    assert_eq!(requests[2].url().query_pairs().count(), 100);
    assert_eq!(requests[3].url().query_pairs().count(), 1);
}

#[tokio::test]
async fn unavailable_responses_are_not_retried_and_retry_after_is_only_text() {
    for status in [401, 403, 429, 503] {
        let mut response = problem(status, "busy");
        response.retry_after = Some("Wed, 23 Dec 2026 00:00:00 GMT".into());
        let (backend, script, _, deadline) = fixture(vec![response], None);
        let error = backend
            .apply(
                &project(),
                &Write::claim(id("p-a"), Actor::new("me").unwrap()),
                deadline,
            )
            .await
            .unwrap_err();
        assert!(matches!(&error, BackendError::Unavailable(_)));
        let text = error.to_string();
        assert!(if status == 401 || status == 403 {
            text.contains("BEADS_HTTP_TOKEN")
        } else {
            text.contains("Retry-After: Wed, 23 Dec 2026")
        });
        assert_eq!(script.requests.lock().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn expired_deadline_performs_no_transport_work() {
    let (backend, script, clock, deadline) = fixture(vec![], None);
    clock.advance(Duration::from_secs(30));
    assert!(matches!(
        backend.context(&project(), deadline).await,
        Err(BackendError::Unavailable(_))
    ));
    assert!(script.requests.lock().unwrap().is_empty());
    assert!(matches!(
        backend.get_many(&project(), &[], deadline).await,
        Err(BackendError::Unavailable(_))
    ));
    assert!(matches!(
        backend.dependencies(&project(), &[], deadline).await,
        Err(BackendError::Unavailable(_))
    ));
}

#[tokio::test]
async fn expiry_after_collision_response_prevents_the_followup_request() {
    struct ExpiringWire {
        script: Arc<Script>,
        clock: Arc<ManualClock>,
    }
    #[async_trait::async_trait]
    impl Wire for ExpiringWire {
        async fn send(&self, request: Request) -> Result<Reply, String> {
            let response = self.script.send(request).await;
            self.clock.advance(Duration::from_secs(30));
            response
        }
    }
    let (mut backend, script, clock, deadline) = fixture(
        vec![problem(409, "already_exists"), reply(200, &row("p-a", "4"))],
        None,
    );
    backend.wire = Arc::new(ExpiringWire {
        script: Arc::clone(&script),
        clock,
    });
    let write = Write::create(
        serde_json::from_value(json!({"actor":"me","id":"p-a","title":"ours"})).unwrap(),
    );
    assert!(matches!(
        backend.apply(&project(), &write, deadline).await,
        Err(BackendError::Unavailable(_))
    ));
    assert_eq!(script.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn malformed_success_revision_is_not_treated_as_an_absent_guard() {
    let (backend, _, _, deadline) = fixture(
        vec![reply(
            200,
            &json!({"issue":row("p-a","6"),"changed":true,"revision":6}),
        )],
        None,
    );
    let write = Write::update(
        id("p-a"),
        serde_json::from_value(json!({"actor":"me","patch":{"title":"ours"}})).unwrap(),
        Revision("5".into()),
    )
    .unwrap();
    assert!(matches!(
        backend.apply(&project(), &write, deadline).await,
        Err(BackendError::Unavailable(_))
    ));
}

#[tokio::test]
async fn replayed_dependency_is_already_done_and_other_refusals_stay_typed() {
    let (backend, script, _, deadline) = fixture(
        vec![
            problem(409, "dependency_exists"),
            problem(409, "not_claimable"),
        ],
        None,
    );
    let write=Write::dep_add(serde_json::from_value(json!({"actor":"me","edges":[{"issue_id":"p-a","depends_on_id":"p-b","type":"blocks"}]})).unwrap());
    assert_eq!(
        backend.apply(&project(), &write, deadline).await.unwrap(),
        Applied::AlreadyDone
    );
    assert!(
        matches!(backend.apply(&project(),&Write::claim(id("p-a"),Actor::new("me").unwrap()),deadline).await,Err(BackendError::Refused { code,.. }) if code=="not_claimable")
    );
    assert_eq!(script.requests.lock().unwrap().len(), 2);
}

#[test]
fn invalid_mounts_are_refused_before_io() {
    for url in [
        "https://bd.test/db/p?q=x",
        "https://bd.test/db/p#fragment",
        "file:///var/bd",
    ] {
        assert!(
            HttpBackend::new(
                Url::parse(url).unwrap(),
                None,
                None,
                Arc::new(ManualClock::default())
            )
            .is_err()
        );
    }
}
