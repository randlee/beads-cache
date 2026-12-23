//! Async v0 backend contract. The existing btit interface remains available.
use crate::{v0, Actor, BeadId, Deadline, ProjectRef, ScopeFilter};
use serde::{Deserialize, Serialize};

/// An opaque revision received from bd, preserved verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Revision(pub String);

/// An opaque paging key, valid only for the same list filters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageCursor(pub String);

/// A timestamp returned by bd, encoded as RFC 3339.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BdInstant(pub String);

/// A list query. At most 200 ids may be sent in one query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListQuery {
    /// Scope predicates.
    pub filter: ScopeFilter,
    /// Exact ids; empty means no id restriction.
    pub ids: Vec<BeadId>,
    /// Strict lower bound in bd's clock, truncated to whole seconds by bd.
    pub updated_after: Option<BdInstant>,
    /// Include all issue classes and closed issues.
    pub all: bool,
}

/// Prototype compatibility name for the planned paging query.
pub type PageQuery = ListQuery;

/// One page of issues and an optional next page key.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// Issues returned on this page.
    pub issues: Vec<v0::IssueWithCounts>,
    /// Opaque cursor for the next page.
    pub next: Option<PageCursor>,
}

/// A local write to send to bd. Guarded writes have a single revision source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "WriteKind", into = "WriteKind")]
pub struct Write(WriteKind);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum WriteKind {
    /// Create an issue.
    Create {
        /// Create body.
        req: v0::CreateIssueRequest,
    },
    /// Update an issue only at the expected revision.
    Update {
        /// Issue id.
        id: BeadId,
        /// Update body.
        req: v0::UpdateIssueRequest,
        /// Prior bd revision.
        expected: Revision,
    },
    /// Close an issue only at the expected revision.
    Close {
        /// Issue id.
        id: BeadId,
        /// Close body.
        req: v0::CloseIssueRequest,
        /// Prior bd revision.
        expected: Revision,
    },
    /// Reopen an issue only at the expected revision.
    Reopen {
        /// Issue id.
        id: BeadId,
        /// Reopen body.
        req: v0::ReopenIssueRequest,
        /// Prior bd revision.
        expected: Revision,
    },
    /// Append a comment.
    Comment {
        /// Issue id.
        id: BeadId,
        /// Comment body.
        req: v0::AddCommentRequest,
    },
    /// Add dependency edges.
    DepAdd {
        /// Dependencies body.
        req: v0::AddDependenciesRequest,
    },
    /// Claim an issue.
    Claim {
        /// Issue id.
        id: BeadId,
        /// Claiming actor.
        actor: Actor,
    },
    /// Release a claim.
    Release {
        /// Issue id.
        id: BeadId,
        /// Release body.
        req: v0::ReleaseIssueRequest,
    },
    /// Renew a claim.
    Heartbeat {
        /// Issue id.
        id: BeadId,
        /// Claiming actor.
        actor: Actor,
    },
}

/// The request body already contains an expected version; the outer guard owns it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("guarded write body must omit expected_version")]
pub struct InvalidWrite;

impl TryFrom<WriteKind> for Write {
    type Error = InvalidWrite;
    fn try_from(kind: WriteKind) -> Result<Self, Self::Error> {
        let embedded = match &kind {
            WriteKind::Update { req, .. } => req.expected_version.is_some(),
            WriteKind::Close { req, .. } => req.expected_version.is_some(),
            WriteKind::Reopen { req, .. } => req.expected_version.is_some(),
            _ => false,
        };
        if embedded {
            Err(InvalidWrite)
        } else {
            Ok(Self(kind))
        }
    }
}
impl From<Write> for WriteKind {
    fn from(value: Write) -> Self {
        value.0
    }
}

/// A borrowed view of a write, for transport implementations.
#[derive(Debug)]
#[allow(
    missing_docs,
    reason = "each field mirrors the matching Write constructor"
)]
pub enum WriteView<'a> {
    /// Create an issue.
    Create { req: &'a v0::CreateIssueRequest },
    /// Update with an outer revision guard.
    Update {
        id: &'a BeadId,
        req: &'a v0::UpdateIssueRequest,
        expected: &'a Revision,
    },
    /// Close with an outer revision guard.
    Close {
        id: &'a BeadId,
        req: &'a v0::CloseIssueRequest,
        expected: &'a Revision,
    },
    /// Reopen with an outer revision guard.
    Reopen {
        id: &'a BeadId,
        req: &'a v0::ReopenIssueRequest,
        expected: &'a Revision,
    },
    /// Append a comment.
    Comment {
        id: &'a BeadId,
        req: &'a v0::AddCommentRequest,
    },
    /// Add dependencies.
    DepAdd { req: &'a v0::AddDependenciesRequest },
    /// Claim an issue.
    Claim { id: &'a BeadId, actor: &'a Actor },
    /// Release an issue.
    Release {
        id: &'a BeadId,
        req: &'a v0::ReleaseIssueRequest,
    },
    /// Renew a claim.
    Heartbeat { id: &'a BeadId, actor: &'a Actor },
}

impl Write {
    /// Creates a create write.
    #[must_use]
    pub fn create(req: v0::CreateIssueRequest) -> Self {
        Self(WriteKind::Create { req })
    }
    /// Constructs a guarded update, rejecting an embedded version.
    ///
    /// # Errors
    /// Returns [`InvalidWrite`] when the request carries `expected_version`.
    pub fn update(
        id: BeadId,
        req: v0::UpdateIssueRequest,
        expected: Revision,
    ) -> Result<Self, InvalidWrite> {
        Self::try_from(WriteKind::Update { id, req, expected })
    }
    /// Constructs a guarded close, rejecting an embedded version.
    ///
    /// # Errors
    /// Returns [`InvalidWrite`] when the request carries `expected_version`.
    pub fn close(
        id: BeadId,
        req: v0::CloseIssueRequest,
        expected: Revision,
    ) -> Result<Self, InvalidWrite> {
        Self::try_from(WriteKind::Close { id, req, expected })
    }
    /// Constructs a guarded reopen, rejecting an embedded version.
    ///
    /// # Errors
    /// Returns [`InvalidWrite`] when the request carries `expected_version`.
    pub fn reopen(
        id: BeadId,
        req: v0::ReopenIssueRequest,
        expected: Revision,
    ) -> Result<Self, InvalidWrite> {
        Self::try_from(WriteKind::Reopen { id, req, expected })
    }
    /// Creates a comment write.
    #[must_use]
    pub fn comment(id: BeadId, req: v0::AddCommentRequest) -> Self {
        Self(WriteKind::Comment { id, req })
    }
    /// Creates a dependency write.
    #[must_use]
    pub fn dep_add(req: v0::AddDependenciesRequest) -> Self {
        Self(WriteKind::DepAdd { req })
    }
    /// Creates a claim write.
    #[must_use]
    pub fn claim(id: BeadId, actor: Actor) -> Self {
        Self(WriteKind::Claim { id, actor })
    }
    /// Creates a release write.
    #[must_use]
    pub fn release(id: BeadId, req: v0::ReleaseIssueRequest) -> Self {
        Self(WriteKind::Release { id, req })
    }
    /// Creates a heartbeat write.
    #[must_use]
    pub fn heartbeat(id: BeadId, actor: Actor) -> Self {
        Self(WriteKind::Heartbeat { id, actor })
    }
    /// Reads a write without exposing a way to violate its invariant.
    #[must_use]
    pub fn view(&self) -> WriteView<'_> {
        match &self.0 {
            WriteKind::Create { req } => WriteView::Create { req },
            WriteKind::Update { id, req, expected } => WriteView::Update { id, req, expected },
            WriteKind::Close { id, req, expected } => WriteView::Close { id, req, expected },
            WriteKind::Reopen { id, req, expected } => WriteView::Reopen { id, req, expected },
            WriteKind::Comment { id, req } => WriteView::Comment { id, req },
            WriteKind::DepAdd { req } => WriteView::DepAdd { req },
            WriteKind::Claim { id, actor } => WriteView::Claim { id, actor },
            WriteKind::Release { id, req } => WriteView::Release { id, req },
            WriteKind::Heartbeat { id, actor } => WriteView::Heartbeat { id, actor },
        }
    }
}

/// Result of a write accepted by the remote store.
#[derive(Debug, Clone, PartialEq)]
pub enum Applied {
    /// Applied, with the remote revision if supplied.
    Ok {
        /// New remote revision.
        revision: Option<Revision>,
    },
    /// The remote operation was already applied.
    AlreadyDone,
}

/// A backend failure classified for outbox handling.
#[derive(Debug, thiserror::Error)]
pub enum BackendError {
    /// The expected revision disagreed with bd's current row.
    #[error("precondition failed on {id}")]
    Precondition {
        /// Issue whose precondition failed.
        id: BeadId,
        /// Current remote issue.
        theirs: Box<v0::IssueDetails>,
    },
    /// bd refused permanently; the problem is retained for the operator.
    #[error("refused: {code}")]
    Refused {
        /// Stable bd error code.
        code: String,
        /// Original problem response.
        problem: Box<v0::Problem>,
    },
    /// Offline, timed out, or temporarily unavailable.
    #[error("unavailable: {0}")]
    Unavailable(String),
}

/// The async interface implemented by local CLI and remote HTTP transports.
/// Implementations check the deadline before I/O and bound each call by it.
#[async_trait::async_trait]
pub trait Backend: Send + Sync {
    /// Read the server context.
    async fn context(
        &self,
        p: &ProjectRef,
        d: Deadline,
    ) -> Result<v0::ContextResponse, BackendError>;
    /// Read a page with a cursor bound to the same query.
    async fn list_page(
        &self,
        p: &ProjectRef,
        q: &ListQuery,
        cursor: Option<&PageCursor>,
        d: Deadline,
    ) -> Result<Page, BackendError>;
    /// Retrieve full issue details by id.
    async fn get_many(
        &self,
        p: &ProjectRef,
        ids: &[BeadId],
        d: Deadline,
    ) -> Result<Vec<v0::IssueDetails>, BackendError>;
    /// Retrieve dependency edges.
    async fn dependencies(
        &self,
        p: &ProjectRef,
        ids: &[BeadId],
        d: Deadline,
    ) -> Result<Vec<v0::Dependency>, BackendError>;
    /// Send a local write.
    async fn apply(&self, p: &ProjectRef, w: &Write, d: Deadline) -> Result<Applied, BackendError>;
}
