//! In-memory prototype of bd's blocked-state predicate; no storage I/O.
use schema::bd::{DependencyRow, IssueRow};
use std::collections::{BTreeMap, BTreeSet};

/// Held rows and edges for one database.
pub struct Graph<'a> {
    /// Issues held by the cache.
    pub issues: &'a [IssueRow],
    /// Dependency rows in bd order.
    pub deps: &'a [DependencyRow],
}

/// Derived blocked status and optional blocked-by listing.
#[derive(Debug, Default)]
pub struct BlockedMap(BTreeMap<String, Option<Vec<String>>>);
impl BlockedMap {
    /// True when the issue is blocked, including listing-omitted gate cases.
    pub fn is_blocked(&self, id: &str) -> bool {
        self.0.contains_key(id)
    }
    /// Listing reasons, or None if the issue is not listed by bd blocked.
    pub fn blocked_by(&self, id: &str) -> Option<&[String]> {
        self.0.get(id).and_then(Option::as_deref)
    }
}

fn issue<'a>(g: &'a Graph<'_>, id: &str) -> Option<&'a IssueRow> {
    g.issues.iter().find(|row| row.id == id)
}
fn settled(row: &IssueRow) -> bool {
    row.pinned || row.status == "closed"
}
fn target(dep: &DependencyRow) -> Option<&str> {
    dep.depends_on_issue_id.as_deref()
}
fn parent_edges<'a>(g: &'a Graph<'_>, id: &str) -> impl Iterator<Item = &'a str> {
    g.deps
        .iter()
        .filter(move |d| d.issue_id == id && d.r#type == "parent-child")
        .filter_map(target)
}
fn below(g: &Graph<'_>, descendant: &str, ancestor: &str, depth: usize) -> bool {
    depth > 0
        && parent_edges(g, descendant).any(|p| p == ancestor || below(g, p, ancestor, depth - 1))
}
fn own_reasons(g: &Graph<'_>, id: &str) -> Vec<String> {
    g.deps
        .iter()
        .filter(|edge| edge.issue_id == id)
        .filter_map(|edge| {
            let to = target(edge)?;
            match edge.r#type.as_str() {
                "blocks" | "conditional-blocks"
                    if issue(g, to).is_some_and(|row| !settled(row)) =>
                {
                    Some(to.to_owned())
                }
                "waits-for" => {
                    let meta: serde_json::Value = edge
                        .metadata
                        .as_deref()
                        .and_then(|s| serde_json::from_str(s).ok())
                        .unwrap_or_default();
                    let children: Vec<_> = g
                        .deps
                        .iter()
                        .filter(|d| d.r#type == "parent-child" && target(d) == Some(to))
                        .filter_map(|d| issue(g, &d.issue_id))
                        .collect();
                    let open = children.iter().any(|row| !settled(row));
                    let any_satisfied = meta.get("gate").and_then(serde_json::Value::as_str)
                        == Some("any-children")
                        && children.iter().any(|row| row.status == "closed");
                    let also = meta
                        .get("also_blocks")
                        .is_some_and(|v| v == "true" || v == true)
                        && issue(g, to).is_some_and(|row| !settled(row));
                    ((open && !any_satisfied) || also).then(|| to.to_owned())
                }
                _ => None,
            }
        })
        .collect()
}
fn state(g: &Graph<'_>, id: &str, active: &mut BTreeSet<String>) -> (bool, bool) {
    let Some(row) = issue(g, id) else {
        return (false, false);
    };
    if settled(row) || !active.insert(id.to_owned()) {
        return (false, false);
    }
    let reasons = own_reasons(g, id);
    let inherited = parent_edges(g, id).any(|parent| state(g, parent, active).1);
    let outside = reasons.iter().any(|reason| !below(g, reason, id, 4));
    active.remove(id);
    (!reasons.is_empty() || inherited, outside || inherited)
}

/// Derives blocked rows. Custom status categories are not yet modeled.
pub fn derive_blocked(g: &Graph<'_>) -> BlockedMap {
    let mut result = BTreeMap::new();
    for row in g.issues {
        if !state(g, &row.id, &mut BTreeSet::new()).0 {
            continue;
        }
        let mut reasons: Vec<String> = g
            .deps
            .iter()
            .filter(|edge| {
                edge.issue_id == row.id
                    && matches!(
                        edge.r#type.as_str(),
                        "blocks" | "conditional-blocks" | "waits-for"
                    )
            })
            .filter_map(target)
            .filter(|to| issue(g, to).is_some_and(|r| !settled(r)))
            .map(str::to_owned)
            .collect();
        if reasons.is_empty() {
            reasons.extend(parent_edges(g, &row.id).take(1).map(str::to_owned));
        }
        result.insert(row.id.clone(), (!reasons.is_empty()).then_some(reasons));
    }
    BlockedMap(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn i(id: &str, status: &str) -> IssueRow {
        IssueRow {
            id: id.into(),
            status: status.into(),
            pinned: false,
        }
    }
    fn d(from: &str, to: &str, kind: &str, metadata: Option<&str>) -> DependencyRow {
        DependencyRow {
            issue_id: from.into(),
            depends_on_issue_id: Some(to.into()),
            r#type: kind.into(),
            metadata: metadata.map(str::to_owned),
        }
    }
    #[test]
    fn epic_close_gate_does_not_darken_its_own_children() {
        let issues = [i("bc-e", "open"), i("bc-c", "open")];
        let deps = [
            d("bc-e", "bc-c", "blocks", None),
            d("bc-c", "bc-e", "parent-child", None),
        ];
        let m = derive_blocked(&Graph {
            issues: &issues,
            deps: &deps,
        });
        assert!(m.is_blocked("bc-e"));
        assert!(!m.is_blocked("bc-c"));
        assert_eq!(m.blocked_by("bc-e"), Some(&["bc-c".to_string()][..]));
        let issues = [i("bc-e", "open"), i("bc-c", "open"), i("bc-x", "open")];
        let deps = [
            d("bc-e", "bc-x", "blocks", None),
            d("bc-c", "bc-e", "parent-child", None),
        ];
        let m = derive_blocked(&Graph {
            issues: &issues,
            deps: &deps,
        });
        assert!(m.is_blocked("bc-c"));
        assert_eq!(m.blocked_by("bc-c"), Some(&["bc-e".to_string()][..]));
    }
}
