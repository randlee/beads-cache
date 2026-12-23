//! Deterministic, read-only v0 prototype fake. Mutation is not yet modeled.
use crate::backend_async::{
    Applied, Backend, BackendError, Page, PageCursor, PageQuery, Write, WriteView,
};
use crate::{rfc3339_to_unix, v0, BeadId, Clock, Deadline, ProjectRef, ScopeFilter};
use std::{collections::BTreeMap, sync::Arc};

/// Immutable test backend. Inputs, clock, and page size are supplied by the test.
pub struct FakeBackend {
    clock: Arc<dyn Clock>,
    issues: BTreeMap<String, v0::IssueDetails>,
    page_size: usize,
    deps: Vec<v0::Dependency>,
}

impl std::fmt::Debug for FakeBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeBackend")
            .field("issues", &self.issues)
            .field("page_size", &self.page_size)
            .finish_non_exhaustive()
    }
}
impl FakeBackend {
    /// Creates an empty fake with a controlled clock.
    #[must_use]
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            issues: BTreeMap::new(),
            page_size: 200,
            deps: Vec::new(),
        }
    }
    /// Adds an issue to a fixture before sharing it.
    #[must_use]
    pub fn with_issue(mut self, issue: v0::IssueDetails) -> Self {
        self.issues.insert(issue.id.clone(), issue);
        self
    }
    /// Adds a stored dependency to this fixture.
    #[must_use]
    pub fn with_dep(mut self, dep: v0::Dependency) -> Self {
        self.deps.push(dep);
        self
    }
    /// Changes the fixture page size, with a minimum of one.
    #[must_use]
    pub fn with_page_size(mut self, page_size: usize) -> Self {
        self.page_size = page_size.max(1);
        self
    }
    fn descends_from(&self, issue: &str, parent: &str) -> bool {
        let mut pending = vec![issue.to_owned()];
        let mut seen = std::collections::BTreeSet::new();
        while let Some(current) = pending.pop() {
            if !seen.insert(current.clone()) {
                continue;
            }
            for edge in &self.deps {
                if edge.issue_id == current && edge.type_ == "parent-child" {
                    if edge.depends_on_id == parent {
                        return true;
                    }
                    pending.push(edge.depends_on_id.clone());
                }
            }
        }
        false
    }
    fn deadline(&self, d: Deadline) -> Result<(), BackendError> {
        if d.expired(self.clock.as_ref()) {
            Err(BackendError::Unavailable("deadline expired".into()))
        } else {
            Ok(())
        }
    }
}

fn matches_scope(issue: &v0::IssueDetails, filter: &ScopeFilter) -> bool {
    match filter {
        ScopeFilter::All => true,
        ScopeFilter::Criteria {
            labels_all,
            labels_any,
            issue_type,
            assignee,
        } => {
            labels_all.iter().all(|label| issue.labels.contains(label))
                && (labels_any.is_empty()
                    || labels_any.iter().any(|label| issue.labels.contains(label)))
                && issue_type
                    .as_ref()
                    .is_none_or(|value| issue.issue_type.as_ref() == Some(value))
                && assignee
                    .as_ref()
                    .is_none_or(|value| issue.assignee.as_ref() == Some(value))
        }
    }
}

fn list_row(issue: &v0::IssueDetails) -> Result<v0::IssueWithCounts, BackendError> {
    let mut value = serde_json::to_value(issue)
        .map_err(|error| BackendError::Unavailable(error.to_string()))?;
    let Some(object) = value.as_object_mut() else {
        return Err(BackendError::Unavailable(
            "prototype fake: issue was not an object".into(),
        ));
    };
    for name in ["dependency_count", "dependent_count", "comment_count"] {
        if object.get(name).is_none_or(serde_json::Value::is_null) {
            object.insert(name.into(), 0.into());
        }
    }
    serde_json::from_value(value).map_err(|error| BackendError::Unavailable(error.to_string()))
}

#[async_trait::async_trait]
impl Backend for FakeBackend {
    async fn context(
        &self,
        _p: &ProjectRef,
        d: Deadline,
    ) -> Result<v0::ContextResponse, BackendError> {
        self.deadline(d)?;
        Err(BackendError::Unavailable(
            "prototype fake: context not modeled".into(),
        ))
    }
    async fn list_page(
        &self,
        _p: &ProjectRef,
        q: &PageQuery,
        cursor: Option<&PageCursor>,
        d: Deadline,
    ) -> Result<Page, BackendError> {
        self.deadline(d)?;
        if q.ids.len() > 200 {
            return Err(BackendError::Unavailable(
                "prototype fake: maximum 200 ids".into(),
            ));
        }
        let bound = q
            .updated_after
            .as_ref()
            .map(|value| {
                rfc3339_to_unix(value).ok_or_else(|| {
                    BackendError::Unavailable("prototype fake: invalid timestamp".into())
                })
            })
            .transpose()?;
        let signature = format!("{q:?}");
        let position = match cursor {
            None => None,
            Some(cursor) => {
                let (original, created, id): (String, String, String) =
                    serde_json::from_str(&cursor.0).map_err(|error| {
                        BackendError::Unavailable(format!(
                            "prototype fake: invalid cursor: {error}"
                        ))
                    })?;
                if original != signature {
                    return Err(BackendError::Unavailable(
                        "prototype fake: changed cursor query".into(),
                    ));
                }
                let instant = chrono::DateTime::parse_from_rfc3339(&created).map_err(|error| {
                    BackendError::Unavailable(format!(
                        "prototype fake: invalid cursor time: {error}"
                    ))
                })?;
                Some((instant, id))
            }
        };
        let mut selected = Vec::new();
        for issue in self.issues.values() {
            if let Some(parent) = &q.parent {
                if !self.descends_from(&issue.id, parent.as_str()) {
                    continue;
                }
            }
            if !q.ids.is_empty() && !q.ids.iter().any(|id| id.as_str() == issue.id) {
                continue;
            }
            if !q.all && issue.status.as_deref() == Some("closed") {
                continue;
            }
            if let Some(bound) = bound {
                let updated = rfc3339_to_unix(&issue.updated_at).ok_or_else(|| {
                    BackendError::Unavailable("prototype fake: invalid issue timestamp".into())
                })?;
                if updated <= bound {
                    continue;
                }
            }
            if !matches_scope(issue, &q.filter) {
                continue;
            }
            let issue = list_row(issue)?;
            let created =
                chrono::DateTime::parse_from_rfc3339(&issue.created_at).map_err(|error| {
                    BackendError::Unavailable(format!(
                        "prototype fake: invalid creation time: {error}"
                    ))
                })?;
            if position.as_ref().is_some_and(|(last_created, last_id)| {
                created > *last_created || (created == *last_created && issue.id <= *last_id)
            }) {
                continue;
            }
            selected.push((created, issue));
        }
        selected.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
        let more = selected.len() > self.page_size;
        let issues: Vec<_> = selected
            .into_iter()
            .take(self.page_size)
            .map(|(_, issue)| issue)
            .collect();
        let next = if more {
            let last = issues.last().ok_or_else(|| {
                BackendError::Unavailable("prototype fake: invalid page size".into())
            })?;
            let token = serde_json::to_string(&(signature, &last.created_at, &last.id))
                .map_err(|error| BackendError::Unavailable(error.to_string()))?;
            Some(PageCursor(token))
        } else {
            None
        };
        Ok(Page { issues, next })
    }

    async fn get_many(
        &self,
        _p: &ProjectRef,
        ids: &[BeadId],
        d: Deadline,
    ) -> Result<Vec<v0::IssueDetails>, BackendError> {
        self.deadline(d)?;
        Ok(ids
            .iter()
            .filter_map(|id| self.issues.get(id.as_str()).cloned())
            .collect())
    }
    async fn dependencies(
        &self,
        _p: &ProjectRef,
        ids: &[BeadId],
        d: Deadline,
    ) -> Result<Vec<v0::Dependency>, BackendError> {
        self.deadline(d)?;
        Ok(self
            .deps
            .iter()
            .filter(|edge| ids.iter().any(|id| id.as_str() == edge.issue_id))
            .cloned()
            .collect())
    }
    async fn apply(
        &self,
        _p: &ProjectRef,
        write: &Write,
        d: Deadline,
    ) -> Result<Applied, BackendError> {
        self.deadline(d)?;
        if let WriteView::Update { id, expected, .. }
        | WriteView::Close { id, expected, .. }
        | WriteView::Reopen { id, expected, .. } = write.view()
        {
            if let Some(issue) = self.issues.get(id.as_str()) {
                if issue.revision != expected.0 {
                    return Err(BackendError::Precondition {
                        id: id.clone(),
                        theirs: Box::new(issue.clone()),
                    });
                }
            }
        }
        Err(BackendError::Unavailable(
            "prototype fake: write application not modeled".into(),
        ))
    }
}
