//! Scratch prototype of the bd v0 read seams.
pub mod query;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use std::{collections::BTreeMap, sync::Arc};

/// Project ids for prototype mounts; values normally come from the store.
#[derive(Clone, Default)]
pub struct ReadState(pub Arc<BTreeMap<String, String>>);

/// Construct the in-process prototype router.
///
/// Only ready and context are exercised; store-backed reads and remaining routes are stubs.
pub fn mount(state: ReadState) -> Router {
    Router::new()
        .route("/db/{db}/v0/beads/ready", get(ready))
        .route("/db/{db}/v0/beads/context", get(context))
        .with_state(state)
}
fn problem(status: StatusCode, code: &str, reason: &str, project: Option<&str>) -> Response {
    let mut body = serde_json::json!({"status":status.as_u16(), "title":status.canonical_reason().unwrap_or("error"),"code":code,"request_id":"prototype","reason":reason});
    if let Some(project) = project {
        body["server_project_id"] = project.into();
        body["param"] = "Bd-Project-Id".into();
    }
    (
        status,
        [(header::CONTENT_TYPE, "application/problem+json")],
        Json(body),
    )
        .into_response()
}
async fn ready(
    State(state): State<ReadState>,
    Path(db): Path<String>,
    headers: HeaderMap,
) -> Response {
    let Some(project) = state.0.get(&db) else {
        return problem(StatusCode::NOT_FOUND, "not_found", "unknown_database", None);
    };
    if headers
        .get("Bd-Project-Id")
        .is_some_and(|h| h.as_bytes() != project.as_bytes())
    {
        return problem(
            StatusCode::BAD_REQUEST,
            "invalid_argument",
            "project_mismatch",
            Some(project),
        );
    }
    Json(serde_json::json!({"items":[]})).into_response()
}
async fn context(State(state): State<ReadState>, Path(db): Path<String>) -> Response {
    match state.0.get(&db) {
        Some(project) => {
            Json(serde_json::json!({"api_version":"v0","wire_revision":2,"project_id":project}))
                .into_response()
        }
        None => problem(StatusCode::NOT_FOUND, "not_found", "unknown_database", None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{Body, to_bytes},
        http::Request,
    };
    use tower::ServiceExt;
    #[tokio::test]
    async fn project_mismatch_is_invalid_argument_with_reason_and_server_id() {
        let state = ReadState(Arc::new(BTreeMap::from([("p".into(), "proj-p".into())])));
        let app = mount(state);
        let request = |path| {
            Request::builder()
                .uri(path)
                .header("Bd-Project-Id", "other")
                .body(Body::empty())
                .unwrap()
        };
        let response = app
            .clone()
            .oneshot(request("/db/p/v0/beads/ready"))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "application/problem+json"
        );
        let body: serde_json::Value =
            serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap())
                .unwrap();
        assert_eq!(
            (
                body["code"].as_str(),
                body["reason"].as_str(),
                body["param"].as_str(),
                body["server_project_id"].as_str()
            ),
            (
                Some("invalid_argument"),
                Some("project_mismatch"),
                Some("Bd-Project-Id"),
                Some("proj-p")
            )
        );
        let response = app
            .oneshot(request("/db/p/v0/beads/context"))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
}
