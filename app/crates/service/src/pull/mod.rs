//! In-memory pull prototype. It does not yet use the SQLite transaction seam.
use sc_beads::{Backend, BackendError, BeadId, Deadline, PageQuery, ProjectRef, ScopeFilter, v0};
use std::collections::{BTreeMap, BTreeSet};

/// Scope membership origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberWhy {
    /// Matches the configured scope.
    Match,
    /// Included as a blocking dependency.
    Blocker,
}
/// An in-memory fixture store; no persistence or concurrent writes are modeled.
#[derive(Debug, Default)]
pub struct PrototypeStore {
    /// Last committed held rows.
    pub rows: BTreeMap<String, v0::IssueDetails>,
    /// Last committed scope membership.
    pub members: BTreeMap<String, MemberWhy>,
}
/// Pull result counters.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PullReport {
    /// Scope matches.
    pub matched: usize,
    /// Added blockers.
    pub blockers: usize,
    /// Details fetched from backend.
    pub fetched: usize,
}

/// Fetch a scope and transitive blocking targets before replacing fixture state.
/// This prototype does not implement durable transactions, exits, gate children,
/// pending writes, conflicts, pruning, or persisted watermarks.
pub async fn pull_scope(
    backend: &dyn Backend,
    store: &mut PrototypeStore,
    project: &ProjectRef,
    filter: ScopeFilter,
    deadline: Deadline,
) -> Result<PullReport, BackendError> {
    let query = PageQuery {
        filter,
        ids: Vec::new(),
        updated_after: None,
        parent: None,
        all: false,
    };
    let mut cursor = None;
    let mut matched = BTreeSet::new();
    loop {
        let page = backend
            .list_page(project, &query, cursor.as_ref(), deadline)
            .await?;
        matched.extend(page.issues.into_iter().map(|row| row.id));
        cursor = page.next;
        if cursor.is_none() {
            break;
        }
    }
    let mut wanted = matched.clone();
    let mut frontier = matched.clone();
    while !frontier.is_empty() {
        let batch: Vec<BeadId> = frontier
            .iter()
            .map(|id| {
                BeadId::new(id.clone())
                    .map_err(|error| BackendError::Unavailable(error.to_string()))
            })
            .collect::<Result<_, _>>()?;
        let deps = backend.dependencies(project, &batch, deadline).await?;
        let mut next = BTreeSet::new();
        for edge in deps {
            if matches!(edge.type_.as_str(), "blocks" | "conditional-blocks")
                && !edge.depends_on_id.starts_with("external:")
                && wanted.insert(edge.depends_on_id.clone())
            {
                next.insert(edge.depends_on_id);
            }
        }
        frontier = next;
    }
    let ids: Vec<BeadId> = wanted
        .iter()
        .map(|id| {
            BeadId::new(id.clone()).map_err(|error| BackendError::Unavailable(error.to_string()))
        })
        .collect::<Result<_, _>>()?;
    let details = backend.get_many(project, &ids, deadline).await?;
    let mut rows = BTreeMap::new();
    let mut members = BTreeMap::new();
    for row in details {
        let why = if matched.contains(&row.id) {
            MemberWhy::Match
        } else {
            MemberWhy::Blocker
        };
        members.insert(row.id.clone(), why);
        rows.insert(row.id.clone(), row);
    }
    let report = PullReport {
        matched: members.values().filter(|v| **v == MemberWhy::Match).count(),
        blockers: members
            .values()
            .filter(|v| **v == MemberWhy::Blocker)
            .count(),
        fetched: rows.len(),
    };
    store.rows = rows;
    store.members = members;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_beads::testing::{ManualClock, v0::FakeBackend};
    use std::{sync::Arc, time::Duration};
    fn issue(id: &str, labels: &[&str]) -> v0::IssueDetails {
        serde_json::from_value(serde_json::json!({"id":id,"title":id,"priority":2,"status":"open","created_at":"2026-01-01T00:00:00Z","updated_at":"2026-01-01T00:00:00Z","revision":"7","labels":labels})).expect("issue")
    }
    fn dep(from: &str, to: &str) -> v0::Dependency {
        serde_json::from_value(serde_json::json!({"issue_id":from,"depends_on_id":to,"type":"blocks","created_at":"2026-01-01T00:00:00Z"})).expect("dependency")
    }
    #[tokio::test]
    async fn pull_adds_out_of_scope_blockers_transitively() {
        let clock = Arc::new(ManualClock::default());
        let deadline = Deadline::after(clock.as_ref(), Duration::from_secs(30));
        let be = FakeBackend::new(clock)
            .with_issue(issue("bc-a", &["team"]))
            .with_issue(issue("bc-b", &[]))
            .with_issue(issue("bc-c", &[]))
            .with_dep(dep("bc-a", "bc-b"))
            .with_dep(dep("bc-b", "bc-c"));
        let mut store = PrototypeStore::default();
        let r = pull_scope(
            &be,
            &mut store,
            &ProjectRef::local(None),
            ScopeFilter::label("team"),
            deadline,
        )
        .await
        .expect("pull");
        assert_eq!((r.matched, r.blockers), (1, 2));
        assert_eq!(
            store.members.into_iter().collect::<Vec<_>>(),
            vec![
                ("bc-a".into(), MemberWhy::Match),
                ("bc-b".into(), MemberWhy::Blocker),
                ("bc-c".into(), MemberWhy::Blocker)
            ]
        );
    }
}
