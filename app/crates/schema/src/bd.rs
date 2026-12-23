//! Minimal bd rows used by the wave 2 graph prototype; full v74 rows are pending.

/// A held issue relevant to blocked-state computation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueRow {
    /// Canonical issue id.
    pub id: String,
    /// bd status.
    pub status: String,
    /// Whether the issue is pinned.
    pub pinned: bool,
}

/// A directed bd edge: issue_id depends on the target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyRow {
    /// Dependent issue id.
    pub issue_id: String,
    /// Held target, or None for a wisp/external target.
    pub depends_on_issue_id: Option<String>,
    /// bd edge type.
    pub r#type: String,
    /// Optional JSON edge annotation.
    pub metadata: Option<String>,
}
