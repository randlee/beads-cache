//! REST adapters. Each handler calls the service and returns its envelope.
//!
//! sc-runtime mounts `/health`. That route reports process liveness only. It
//! does not check the application database. `GET /ready` is this project's
//! readiness route: it probes store connectivity and is not liveness.

use crate::service::Stores;
use axum::extract::State;
use sc_command::Envelope;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

/// Routes without state. The widget example routes are not registered.
pub fn openapi_router() -> OpenApiRouter<Stores> {
    OpenApiRouter::new().routes(routes!(ready_route))
}

/// Project router. OpenAPI and `/health` are mounted by sc-runtime.
///
/// `GET /ready` stays on this router so it can read [`Stores`].
pub fn router(stores: Stores) -> OpenApiRouter {
    openapi_router().with_state(stores)
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
struct ReadyBody {
    status: &'static str,
}

#[utoipa::path(
    get,
    path = "/ready",
    responses((status = 200, description = "Stores are reachable", body = ReadyBody))
)]
async fn ready_route(State(stores): State<Stores>) -> Envelope<ReadyBody> {
    Envelope::from(
        crate::service::ready(&stores)
            .await
            .map(|()| ReadyBody { status: "ready" }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openapi_paths_are_readiness_only() {
        let router = openapi_router();
        let spec = router.get_openapi();
        let paths: Vec<&str> = spec.paths.paths.keys().map(String::as_str).collect();
        assert!(
            paths.contains(&"/ready"),
            "ready path missing from {paths:?}"
        );
        assert!(
            !paths.iter().any(|path| path.contains("widget")),
            "widget route still registered: {paths:?}"
        );
    }
}
