//! Narrow query prototype: equality, AND and OR for status and priority.
//! Other operators, fields, sorting modes and full bd syntax remain unimplemented.
use sc_beads::v0;

/// A supported expression.
#[derive(Debug, Clone)]
pub enum Node {
    /// Equality on status or priority.
    Equal(String, String),
    /// Conjunction.
    And(Box<Node>, Box<Node>),
    /// Disjunction.
    Or(Box<Node>, Box<Node>),
}
/// A cached issue and its associated query fields.
pub struct Held<'a> {
    /// The issue to evaluate.
    pub issue: &'a v0::Issue,
    /// The issue's labels.
    pub labels: &'a [String],
    /// Parent identifier, if any.
    pub parent: Option<&'a str>,
}
/// Prototype query error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryError(pub String);
/// Selection options.
#[derive(Debug, Clone)]
pub struct Select {
    /// Include closed issues.
    pub all: bool,
    /// Only `id` is implemented.
    pub sort: Option<String>,
    /// Reverse the sorted order.
    pub reverse: bool,
    /// Maximum rows; zero means unlimited.
    pub limit: u32,
}
/// Parse the supported equality expressions.
///
/// # Errors
/// Returns an error for unsupported or malformed expressions.
pub fn parse(q: &str) -> Result<Node, QueryError> {
    fn parts(q: &str, op: &str) -> Option<Vec<String>> {
        let words: Vec<_> = q.split_whitespace().collect();
        let mut groups = vec![Vec::new()];
        let mut found = false;
        for w in words {
            if w.eq_ignore_ascii_case(op) {
                found = true;
                groups.push(Vec::new());
            } else {
                groups.last_mut().expect("one group").push(w);
            }
        }
        found.then(|| groups.into_iter().map(|g| g.join(" ")).collect())
    }
    for (keyword, disjunction) in [("OR", true), ("AND", false)] {
        if let Some(groups) = parts(q, keyword) {
            let mut nodes = groups.iter().map(|g| parse(g));
            let mut n = nodes.next().expect("one group")?;
            for rhs in nodes {
                n = if disjunction {
                    Node::Or(Box::new(n), Box::new(rhs?))
                } else {
                    Node::And(Box::new(n), Box::new(rhs?))
                };
            }
            return Ok(n);
        }
    }
    let (field, value) = q.split_once('=').ok_or_else(|| QueryError(q.into()))?;
    let (field, value) = (field.trim(), value.trim());
    if !matches!(field, "status" | "priority")
        || value.is_empty()
        || value.contains('=')
        || (field == "priority" && value.parse::<i64>().is_err())
    {
        return Err(QueryError(q.into()));
    }
    Ok(Node::Equal(field.into(), value.into()))
}
fn matches(n: &Node, issue: &v0::Issue) -> bool {
    match n {
        Node::Equal(f, v) if f == "status" => issue.status.as_deref() == Some(v.as_str()),
        Node::Equal(_, v) => v.parse::<i64>() == Ok(issue.priority),
        Node::And(a, b) => matches(a, issue) && matches(b, issue),
        Node::Or(a, b) => matches(a, issue) || matches(b, issue),
    }
}
/// Whether an expression names status.
pub fn mentions_status(n: &Node) -> bool {
    match n {
        Node::Equal(f, _) => f == "status",
        Node::And(a, b) | Node::Or(a, b) => mentions_status(a) || mentions_status(b),
    }
}
/// Select matching rows from the supplied held set.
///
/// # Errors
/// Returns an error for a sort other than `id` in this prototype.
pub fn select(rows: &[Held<'_>], n: &Node, s: &Select) -> Result<(Vec<usize>, bool), QueryError> {
    if s.sort.as_deref().is_some_and(|sort| sort != "id") {
        return Err(QueryError("unsupported sort".into()));
    }
    let mut ids: Vec<_> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            (s.all || mentions_status(n) || r.issue.status.as_deref() != Some("closed"))
                && matches(n, r.issue)
        })
        .map(|(i, _)| i)
        .collect();
    ids.sort_by(|&a, &b| rows[a].issue.id.cmp(&rows[b].issue.id));
    if s.reverse {
        ids.reverse();
    }
    let has_more = s.limit != 0 && ids.len() > s.limit as usize;
    if s.limit != 0 {
        ids.truncate(s.limit as usize);
    }
    Ok((ids, has_more))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn issue(id: &str, status: &str, priority: i64) -> v0::Issue {
        serde_json::from_value(serde_json::json!({"id":id,"title":id,"priority":priority,"status":status,"created_at":"2026-01-01T00:00:00Z","updated_at":"2026-01-01T00:00:00Z"})).expect("issue")
    }
    #[test]
    fn select_respects_precedence_and_closed_exclusion() {
        let rows = [
            issue("bc-1", "open", 1),
            issue("bc-2", "closed", 1),
            issue("bc-3", "open", 3),
        ];
        let held: Vec<_> = rows
            .iter()
            .map(|i| Held {
                issue: i,
                labels: &[],
                parent: None,
            })
            .collect();
        let opts = Select {
            all: false,
            sort: Some("id".into()),
            reverse: false,
            limit: 50,
        };
        let ids = |q: &str, s: &Select| -> Vec<&str> {
            select(&held, &parse(q).unwrap(), s)
                .unwrap()
                .0
                .into_iter()
                .map(|i| rows[i].id.as_str())
                .collect()
        };
        assert_eq!(ids("priority=1 OR priority=3", &opts), ["bc-1", "bc-3"]);
        assert_eq!(
            ids(
                "priority=1",
                &Select {
                    all: true,
                    ..opts.clone()
                }
            ),
            ["bc-1", "bc-2"]
        );
        assert_eq!(ids("status=closed AND priority=1", &opts), ["bc-2"]);
        assert_eq!(
            ids("priority=3 OR priority=1 AND status=closed", &opts),
            ["bc-2", "bc-3"]
        );
        assert!(parse("priority=").is_err());
    }
}
