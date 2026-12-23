//! Remote bd v0 transport with deterministic request and response seams.
//!
//! The caller supplies credentials, the configured project identity and a clock.
//! Every operation shares its deadline across all chunks and conflict refetches.
//! Retry policy belongs to the outbox; this crate makes each request once.

use std::sync::Arc;

use reqwest::{Method, Request};
use sc_beads::backend_async::{
    Applied, Backend, BackendError, Page, PageCursor, PageQuery, Revision, Write, WriteView,
};
use sc_beads::{BeadId, Clock, Deadline, ProjectRef, ScopeFilter, v0};
use secrecy::ExposeSecret;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

pub use secrecy::SecretString;
pub use url::Url;

/// Bearer-token variable read by the daemon, never by this library.
pub const TOKEN_ENV: &str = "BEADS_HTTP_TOKEN";

/// A mount root containing an unsupported query or fragment.
#[derive(Debug, thiserror::Error)]
#[error("bd base URL must be HTTP(S) without query or fragment: {0}")]
pub struct InvalidBase(pub Url);

/// Implements the shared backend against a configured remote mount.
pub struct HttpBackend {
    base: Url,
    client: reqwest::Client,
    token: Option<SecretString>,
    project_id: Option<String>,
    clock: Arc<dyn Clock>,
    wire: Arc<dyn Wire>,
}

impl std::fmt::Debug for HttpBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpBackend")
            .field("base", &self.base)
            .field("token", &"<redacted>")
            .field("project_id", &self.project_id)
            .finish_non_exhaustive()
    }
}

struct Reply {
    status: u16,
    problem: bool,
    retry_after: Option<String>,
    body: Vec<u8>,
}

#[async_trait::async_trait]
trait Wire: Send + Sync {
    async fn send(&self, request: Request) -> Result<Reply, String>;
}

struct Network(reqwest::Client);

#[async_trait::async_trait]
impl Wire for Network {
    async fn send(&self, request: Request) -> Result<Reply, String> {
        let response = self.0.execute(request).await.map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let problem = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.split(';').next() == Some("application/problem+json"));
        let retry_after = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let body = response.bytes().await.map_err(|e| e.to_string())?.to_vec();
        Ok(Reply {
            status,
            problem,
            retry_after,
            body,
        })
    }
}

impl HttpBackend {
    /// Creates a transport using a caller-pinned project identity.
    ///
    /// # Errors
    /// Rejects non-HTTP(S) URLs and any query or fragment in the mount root.
    pub fn new(
        mut base: Url,
        token: Option<SecretString>,
        project_id: Option<String>,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, InvalidBase> {
        if !matches!(base.scheme(), "http" | "https")
            || base.query().is_some()
            || base.fragment().is_some()
        {
            return Err(InvalidBase(base));
        }
        if !base.path().ends_with('/') {
            base.set_path(&format!("{}/", base.path()));
        }
        let client = reqwest::Client::new();
        Ok(Self {
            base,
            token,
            project_id,
            clock,
            wire: Arc::new(Network(client.clone())),
            client,
        })
    }

    fn url(&self, segments: &[&str]) -> Result<Url, BackendError> {
        let mut url = self.base.clone();
        let mut path = url
            .path_segments_mut()
            .map_err(|()| unavailable("base cannot hold path segments"))?;
        path.pop_if_empty()
            .extend(["v0", "beads"])
            .extend(segments.iter().copied());
        drop(path);
        Ok(url)
    }

    async fn request(
        &self,
        method: Method,
        url: Url,
        body: Option<&Value>,
        d: Deadline,
    ) -> Result<Reply, BackendError> {
        let remaining = d.remaining(self.clock.as_ref());
        if remaining.is_zero() {
            return Err(unavailable("deadline expired"));
        }
        let mut request = self
            .client
            .request(method, url)
            .header(reqwest::header::ACCEPT, "application/json")
            .timeout(remaining);
        if let Some(token) = &self.token {
            request = request.bearer_auth(token.expose_secret());
        }
        if let Some(id) = &self.project_id {
            request = request.header("Bd-Project-Id", id);
        }
        if let Some(body) = body {
            request = request.json(body);
        }
        let request = request.build().map_err(unavailable)?;
        self.wire.send(request).await.map_err(unavailable)
    }

    async fn read<T: DeserializeOwned>(
        &self,
        method: Method,
        url: Url,
        body: Option<&Value>,
        d: Deadline,
    ) -> Result<T, BackendError> {
        let reply = self.request(method, url, body, d).await?;
        if !(200..300).contains(&reply.status) {
            return Err(classify(reply));
        }
        serde_json::from_slice(&reply.body).map_err(unavailable)
    }

    async fn theirs(&self, id: &BeadId, d: Deadline) -> Result<BackendError, BackendError> {
        let row = self
            .read(Method::GET, self.url(&["issues", id.as_str()])?, None, d)
            .await?;
        Ok(BackendError::Precondition {
            id: id.clone(),
            theirs: Box::new(row),
        })
    }
    async fn classify_write(
        &self,
        reply: Reply,
        expected: Option<(&BeadId, &Revision)>,
        collision: Option<String>,
        dep_add: bool,
        d: Deadline,
    ) -> Result<Applied, BackendError> {
        let problem = if reply.problem {
            serde_json::from_slice::<v0::Problem>(&reply.body).ok()
        } else {
            None
        };
        if reply.status == 409 {
            match problem.as_ref().map(|p| p.code.as_str()) {
                Some("dependency_exists") if dep_add => return Ok(Applied::AlreadyDone),
                Some("precondition_failed") if expected.is_some() => {
                    if let Some((id, _)) = expected {
                        return Err(self.theirs(id, d).await?);
                    }
                }
                Some("already_exists") => {
                    if let Some(id) = collision {
                        return Err(self
                            .theirs(&BeadId::new(id).map_err(unavailable)?, d)
                            .await?);
                    }
                }
                _ => {}
            }
        }
        Err(classify(reply))
    }
}

fn unavailable(value: impl std::fmt::Display) -> BackendError {
    BackendError::Unavailable(value.to_string())
}

fn classify(reply: Reply) -> BackendError {
    if matches!(reply.status, 401 | 403) {
        return unavailable("unauthenticated: check BEADS_HTTP_TOKEN");
    }
    if reply.status == 429 || reply.status >= 500 || !reply.problem {
        return unavailable(format!(
            "HTTP {}{}",
            reply.status,
            reply
                .retry_after
                .map_or_else(String::new, |v| format!("; Retry-After: {v}"))
        ));
    }
    match serde_json::from_slice::<v0::Problem>(&reply.body) {
        Ok(problem) => BackendError::Refused {
            code: problem.code.clone(),
            problem: Box::new(problem),
        },
        Err(error) => unavailable(format!("HTTP {} malformed problem: {error}", reply.status)),
    }
}

fn body(req: &impl Serialize) -> Result<Value, BackendError> {
    serde_json::to_value(req).map_err(unavailable)
}

#[async_trait::async_trait]
impl Backend for HttpBackend {
    async fn context(
        &self,
        _p: &ProjectRef,
        d: Deadline,
    ) -> Result<v0::ContextResponse, BackendError> {
        self.read(Method::GET, self.url(&["context"])?, None, d)
            .await
    }

    async fn list_page(
        &self,
        _p: &ProjectRef,
        q: &PageQuery,
        cursor: Option<&PageCursor>,
        d: Deadline,
    ) -> Result<Page, BackendError> {
        if q.ids.len() > 200 {
            return Err(unavailable("list_page accepts at most 200 ids"));
        }
        let mut url = self.url(&["issues"])?;
        {
            let mut pairs = url.query_pairs_mut();
            match &q.filter {
                ScopeFilter::All => {}
                ScopeFilter::Criteria {
                    labels_all,
                    labels_any,
                    issue_type,
                    assignee,
                } => {
                    for label in labels_all {
                        pairs.append_pair("label", label);
                    }
                    for label in labels_any {
                        pairs.append_pair("label_any", label);
                    }
                    if let Some(value) = issue_type {
                        pairs.append_pair("type", value);
                    }
                    if let Some(value) = assignee {
                        pairs.append_pair("assignee", value);
                    }
                }
                _ => return Err(unavailable("unsupported scope filter")),
            }
            for id in &q.ids {
                pairs.append_pair("id", id.as_str());
            }
            if let Some(time) = &q.updated_after {
                pairs.append_pair("updated_after", &time.0);
            }
            if let Some(cursor) = cursor {
                pairs.append_pair("cursor", &cursor.0);
            }
            if q.all {
                for key in [
                    "all",
                    "include_templates",
                    "include_gates",
                    "include_infra",
                    "include_ephemeral",
                ] {
                    pairs.append_pair(key, "true");
                }
            }
        }
        let page: v0::IssuesPage = self.read(Method::GET, url, None, d).await?;
        Ok(Page {
            issues: page.items,
            next: page.next_cursor.map(PageCursor),
        })
    }

    async fn get_many(
        &self,
        _p: &ProjectRef,
        ids: &[BeadId],
        d: Deadline,
    ) -> Result<Vec<v0::IssueDetails>, BackendError> {
        if d.expired(self.clock.as_ref()) {
            return Err(unavailable("deadline expired"));
        }
        let mut rows = Vec::new();
        for chunk in ids.chunks(1000) {
            let request = json!({"ids": chunk.iter().map(BeadId::as_str).collect::<Vec<_>>()});
            let page: v0::BatchGetIssuesResult = self
                .read(
                    Method::POST,
                    self.url(&["issues:batchGet"])?,
                    Some(&request),
                    d,
                )
                .await?;
            for issue in page.issues {
                rows.push(serde_json::from_value(body(&issue)?).map_err(unavailable)?);
            }
        }
        Ok(rows)
    }

    async fn dependencies(
        &self,
        _p: &ProjectRef,
        ids: &[BeadId],
        d: Deadline,
    ) -> Result<Vec<v0::Dependency>, BackendError> {
        if d.expired(self.clock.as_ref()) {
            return Err(unavailable("deadline expired"));
        }
        let mut rows = Vec::new();
        for chunk in ids.chunks(100) {
            let mut url = self.url(&["dependencies"])?;
            for id in chunk {
                url.query_pairs_mut().append_pair("issue_id", id.as_str());
            }
            let page: v0::DependencyEdges = self.read(Method::GET, url, None, d).await?;
            rows.extend(page.items);
        }
        Ok(rows)
    }

    async fn apply(
        &self,
        _p: &ProjectRef,
        w: &Write,
        d: Deadline,
    ) -> Result<Applied, BackendError> {
        let (method, url, mut request, expected, collision, dep_add) = match w.view() {
            WriteView::Create { req } => (
                Method::POST,
                self.url(&["issues"])?,
                body(req)?,
                None,
                req.id.as_ref().map(|id| id.as_str().to_owned()),
                false,
            ),
            WriteView::Update { id, req, expected } => (
                Method::PATCH,
                self.url(&["issues", id.as_str()])?,
                body(req)?,
                Some((id, expected)),
                None,
                false,
            ),
            WriteView::Close { id, req, expected } => (
                Method::POST,
                self.url(&["issues", &format!("{id}:close")])?,
                body(req)?,
                Some((id, expected)),
                None,
                false,
            ),
            WriteView::Reopen { id, req, expected } => (
                Method::POST,
                self.url(&["issues", &format!("{id}:reopen")])?,
                body(req)?,
                Some((id, expected)),
                None,
                false,
            ),
            WriteView::Comment { id, req } => (
                Method::POST,
                self.url(&["issues", id.as_str(), "comments"])?,
                body(req)?,
                None,
                None,
                false,
            ),
            WriteView::DepAdd { req } => (
                Method::POST,
                self.url(&["dependencies:add"])?,
                body(req)?,
                None,
                None,
                true,
            ),
            WriteView::Claim { id, actor } => (
                Method::POST,
                self.url(&["issues", &format!("{id}:claim")])?,
                json!({"actor": actor.as_str()}),
                None,
                None,
                false,
            ),
            WriteView::Release { id, req } => (
                Method::POST,
                self.url(&["issues", &format!("{id}:release")])?,
                body(req)?,
                None,
                None,
                false,
            ),
            WriteView::Heartbeat { id, actor } => (
                Method::POST,
                self.url(&["issues", &format!("{id}:heartbeat")])?,
                json!({"actor": actor.as_str()}),
                None,
                None,
                false,
            ),
        };
        if let Some((_, revision)) = expected {
            request
                .as_object_mut()
                .ok_or_else(|| unavailable("write request must be an object"))?
                .insert("expected_version".to_owned(), json!(revision.0));
        }
        let reply = self.request(method, url, Some(&request), d).await?;
        if !(200..300).contains(&reply.status) {
            return self
                .classify_write(reply, expected, collision, dep_add, d)
                .await;
        }
        decode_applied(w, &reply.body)
    }
}

fn decode_applied(w: &Write, bytes: &[u8]) -> Result<Applied, BackendError> {
    let response: Value = serde_json::from_slice(bytes).map_err(unavailable)?;
    let token = response
        .get("revision")
        .or_else(|| response.get("issue").and_then(|i| i.get("revision")));
    let revision = token
        .map(|token| {
            token
                .as_str()
                .map(|r| Revision(r.to_owned()))
                .ok_or_else(|| unavailable("response revision must be a string"))
        })
        .transpose()?;
    match w.view() {
        WriteView::Create { .. } => validate::<v0::Issue>(response)?,
        WriteView::Update { .. } => validate::<v0::UpdateIssueResponse>(response)?,
        WriteView::Close { .. } => validate::<v0::CloseIssueResponse>(response)?,
        WriteView::Reopen { .. } => validate::<v0::ReopenIssueResponse>(response)?,
        WriteView::Comment { .. } => validate::<v0::Comment>(response)?,
        WriteView::DepAdd { .. } => validate::<v0::AddDependenciesResponse>(response)?,
        WriteView::Claim { .. } => validate::<v0::ClaimResponse>(response)?,
        WriteView::Release { .. } => validate::<v0::ReleaseIssueResponse>(response)?,
        WriteView::Heartbeat { .. } => validate::<v0::HeartbeatIssueResponse>(response)?,
    }
    Ok(Applied::Ok { revision })
}

fn validate<T: DeserializeOwned>(value: Value) -> Result<(), BackendError> {
    serde_json::from_value::<T>(value)
        .map(|_| ())
        .map_err(unavailable)
}

#[cfg(test)]
mod tests;
