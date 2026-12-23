//! Deterministic in-memory prototype of local writes, outbox ordering and conflicts.
//!
//! This module proves the service seams while the Wave 2 SQLite store and bd
//! routes are still being developed. It has no process, network, clock or lock.
use std::collections::{BTreeMap, BTreeSet};

use sc_beads::{
    BeadId, Deadline, ProjectRef,
    backend_async::{Applied, Backend, BackendError, Revision, Write},
    v0,
};

fn is_create(write: &Write) -> bool {
    matches!(
        write.view(),
        sc_beads::backend_async::WriteView::Create { .. }
    )
}
fn is_guarded(write: &Write) -> bool {
    matches!(
        write.view(),
        sc_beads::backend_async::WriteView::Create { .. }
            | sc_beads::backend_async::WriteView::Update { .. }
            | sc_beads::backend_async::WriteView::Close { .. }
            | sc_beads::backend_async::WriteView::Reopen { .. }
    )
}

/// A cached issue plus the last revision confirmed by bd.
#[derive(Debug, Clone, PartialEq)]
pub struct CachedIssue {
    /// Locally served row.
    pub row: v0::IssueDetails,
    /// Last bd-confirmed revision; absent for a local create.
    pub base_revision: Option<Revision>,
}

/// A pending write and its cross-issue prerequisites.
#[derive(Debug, Clone)]
pub struct Entry {
    /// Monotonic in-memory sequence number.
    pub seq: u64,
    /// Target issue.
    pub issue: BeadId,
    /// Immutable outbound operation.
    pub write: Write,
    /// Entry sequences that must be confirmed first.
    pub after: BTreeSet<u64>,
    /// Current delivery state.
    pub state: EntryState,
}

/// Outbox state. Resolved and confirmed entries satisfy after-edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryState {
    Pending,
    Conflict,
    Refused,
    Resolved,
    Confirmed,
}

/// A retained three-way conflict.
#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
    /// Outbox sequence, the conflict's stable prototype id.
    pub seq: u64,
    /// Last locally served row.
    pub ours: v0::IssueDetails,
    /// Current bd row.
    pub theirs: v0::IssueDetails,
    /// Last bd-confirmed revision, if known.
    pub base_revision: Option<Revision>,
}

/// In-memory substitute for E1.1 storage; a real transaction is one `apply` call.
#[derive(Debug, Default)]
pub struct MemoryStore {
    /// Rows served from the local cache.
    pub issues: BTreeMap<BeadId, CachedIssue>,
    /// Outbox rows in sequence order.
    pub outbox: Vec<Entry>,
    /// Retained conflicts.
    pub conflicts: Vec<Conflict>,
    next_seq: u64,
}

/// The input seam that Wave 2's local rules will produce after validating a request.
#[derive(Debug, Clone)]
pub struct AcceptedWrite {
    /// Local row after applying the request and bumping its local revision.
    pub row: v0::IssueDetails,
    /// Outbound write, already built through `sc_beads::Write` constructors.
    pub write: Write,
    /// Every locally-created id referenced by this write.
    pub references: Vec<BeadId>,
}

/// Local-write service over the in-memory store.
#[derive(Debug, Default)]
pub struct Writes;

/// Minimal pusher seam; tests feed fixed results without a clock or deadline.
#[async_trait::async_trait]
pub trait ApplyBackend: Send + Sync {
    /// Applies one write.
    async fn apply(&self, project: &ProjectRef, write: &Write) -> Result<Applied, BackendError>;
}

/// Adapter for a real `Backend`, with the caller's deadline supplied explicitly.
pub struct BackendAdapter<'a, B: Backend + ?Sized> {
    /// Backend implementation.
    pub backend: &'a B,
    /// Deadline provided by the pusher owner.
    pub deadline: Deadline,
}

#[async_trait::async_trait]
impl<B: Backend + ?Sized> ApplyBackend for BackendAdapter<'_, B> {
    async fn apply(&self, project: &ProjectRef, write: &Write) -> Result<Applied, BackendError> {
        Backend::apply(self.backend, project, write, self.deadline).await
    }
}

impl Writes {
    /// Atomically stores a validated local row, outbox write and create dependencies.
    /// No backend is accepted or called here. This prototype's caller supplies a
    /// validated `AcceptedWrite`; E2.1's bd-compatible validation is a Wave 2 stub.
    pub fn apply(store: &mut MemoryStore, issue: BeadId, accepted: AcceptedWrite) -> u64 {
        let seq = store.next_seq + 1;
        let after = accepted
            .references
            .iter()
            .filter_map(|id| {
                store
                    .outbox
                    .iter()
                    .rev()
                    .find(|entry| {
                        entry.issue == *id
                            && entry.state == EntryState::Pending
                            && is_create(&entry.write)
                    })
                    .map(|entry| entry.seq)
            })
            .collect();
        let base_revision = store
            .issues
            .get(&issue)
            .and_then(|cached| cached.base_revision.clone());
        store.issues.insert(
            issue.clone(),
            CachedIssue {
                row: accepted.row,
                base_revision,
            },
        );
        store.outbox.push(Entry {
            seq,
            issue,
            write: accepted.write,
            after,
            state: EntryState::Pending,
        });
        store.next_seq = seq;
        seq
    }
}

/// Local id allocation sketch using the seed fields and nonce count from plan §3.4.
/// The base36 truncation is not verified against bd's `base36_short`; this is not yet a
/// compatibility implementation. The plan's adaptive shorter-id policy is also omitted.
pub fn mint_id(
    prefix: &str,
    title: &str,
    description: &str,
    creator: &str,
    unix_nanos: i128,
    mut taken: impl FnMut(&str) -> bool,
) -> Result<BeadId, MintError> {
    use sha2::{Digest, Sha256};
    for nonce in 0..10 {
        let seed = format!("{title}|{description}|{creator}|{unix_nanos}|{nonce}");
        let digest = Sha256::digest(seed.as_bytes());
        let mut value = digest.to_vec();
        let mut digits = Vec::with_capacity(50);
        while value.iter().any(|byte| *byte != 0) {
            let mut remainder = 0u16;
            for byte in &mut value {
                let current = (remainder << 8) | u16::from(*byte);
                *byte = (current / 36) as u8;
                remainder = current % 36;
            }
            digits.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[usize::from(remainder)]);
        }
        digits.reverse();
        let suffix = String::from_utf8(digits).map_err(|_| MintError::Exhausted)?;
        let id = format!("{prefix}-{}", &suffix[..8.min(suffix.len())]);
        if !taken(&id) {
            return BeadId::new(id).map_err(|_| MintError::InvalidPrefix);
        }
    }
    Err(MintError::Exhausted)
}

/// Failure to mint a local id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MintError {
    /// Prefix cannot form a BeadId.
    InvalidPrefix,
    /// All ten deterministic nonce candidates were already held.
    Exhausted,
}

/// Delivery counts for one deterministic pusher pass.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PushReport {
    /// Confirmed entries.
    pub pushed: usize,
    /// New conflicts.
    pub conflicts: usize,
    /// Permanent refusals.
    pub refused: usize,
    /// Temporarily unavailable entries.
    pub deferred: usize,
}

/// Sends eligible entries in sequence order. No retry loop: unavailable stops this pass.
pub async fn push_once<B: ApplyBackend + ?Sized>(
    store: &mut MemoryStore,
    backend: &B,
    project: &ProjectRef,
) -> PushReport {
    push_once_with_hook(store, backend, project, |_| Ok::<(), ()>(())).await
}

/// Pusher core; a post-commit hook failure does not stop later delivery.
pub async fn push_once_with_hook<B, H, E>(
    store: &mut MemoryStore,
    backend: &B,
    project: &ProjectRef,
    mut on_conflict: H,
) -> PushReport
where
    B: ApplyBackend + ?Sized,
    H: FnMut(&Conflict) -> Result<(), E>,
{
    let mut report = PushReport::default();
    let mut blocked_issues = BTreeSet::new();
    let mut ready: Vec<usize> = (0..store.outbox.len()).collect();
    ready.sort_by_key(|i| store.outbox[*i].seq);
    for i in ready {
        if store.outbox[i].state != EntryState::Pending {
            continue;
        }
        let (issue, seq, after, write) = {
            let entry = &store.outbox[i];
            (
                entry.issue.clone(),
                entry.seq,
                entry.after.clone(),
                entry.write.clone(),
            )
        };
        if blocked_issues.contains(&issue)
            || after.iter().any(|seq| {
                store
                    .outbox
                    .iter()
                    .find(|prior| prior.seq == *seq)
                    .is_some_and(|prior| {
                        !matches!(prior.state, EntryState::Confirmed | EntryState::Resolved)
                    })
            })
        {
            continue;
        }
        let result = backend.apply(project, &write).await;
        match result {
            Ok(Applied::Ok { .. } | Applied::AlreadyDone) => {
                store.outbox[i].state = EntryState::Confirmed;
                report.pushed += 1;
            }
            Err(BackendError::Precondition { theirs, .. }) if is_guarded(&write) => {
                let ours = store
                    .issues
                    .get(&issue)
                    .expect("validated write has a local row")
                    .row
                    .clone();
                let base_revision = store
                    .issues
                    .get(&issue)
                    .and_then(|cached| cached.base_revision.clone());
                store.conflicts.push(Conflict {
                    seq,
                    ours,
                    theirs: *theirs,
                    base_revision,
                });
                let conflict = store.conflicts.last().expect("just inserted").clone();
                store.outbox[i].state = EntryState::Conflict;
                blocked_issues.insert(issue);
                report.conflicts += 1;
                let _ = on_conflict(&conflict);
            }
            Err(BackendError::Unavailable(_)) => {
                report.deferred += 1;
                break;
            }
            Err(BackendError::Refused { .. } | BackendError::Precondition { .. }) => {
                store.outbox[i].state = EntryState::Refused;
                blocked_issues.insert(issue);
                report.refused += 1;
            }
        }
    }
    report
}

/// Prototype resolution marker: preserves the local row and updates its base revision.
/// It does not yet enqueue the follow-up Update required by E2.3's complete Ours resolution.
pub fn keep_ours(store: &mut MemoryStore, seq: u64) -> bool {
    let Some(conflict) = store
        .conflicts
        .iter()
        .find(|conflict| conflict.seq == seq)
        .cloned()
    else {
        return false;
    };
    if let Some(entry) = store.outbox.iter_mut().find(|entry| entry.seq == seq) {
        entry.state = EntryState::Resolved;
    }
    if let Some(cached) = store
        .issues
        .get_mut(&BeadId::new(conflict.ours.id.clone()).expect("stored id"))
    {
        cached.base_revision = Some(Revision(conflict.theirs.revision.clone()));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn issue(id: &str, rev: &str) -> v0::IssueDetails {
        let json = serde_json::json!({"id":id,"title":"title","priority":2,"created_at":"2026-12-22T00:00:00Z","updated_at":"2026-12-22T00:00:00Z","revision":rev,"status":"open"});
        serde_json::from_value(json).expect("valid v0 issue")
    }
    fn close(id: &str, rev: &str) -> Write {
        let req: v0::CloseIssueRequest =
            serde_json::from_value(serde_json::json!({"actor":"me"})).expect("close request");
        Write::close(BeadId::new(id).unwrap(), req, Revision(rev.into())).unwrap()
    }
    #[derive(Debug)]
    enum BackendResult {
        Offline,
        Moved(Box<v0::IssueDetails>),
    }
    #[derive(Debug)]
    struct PrototypeBackend(BackendResult);
    #[async_trait::async_trait]
    impl ApplyBackend for PrototypeBackend {
        async fn apply(&self, _: &ProjectRef, write: &Write) -> Result<Applied, BackendError> {
            let id = match write.view() {
                sc_beads::backend_async::WriteView::Close { id, .. }
                | sc_beads::backend_async::WriteView::Update { id, .. }
                | sc_beads::backend_async::WriteView::Reopen { id, .. } => id,
                _ => unreachable!("test enqueues a guarded close"),
            };
            match &self.0 {
                BackendResult::Offline => Err(BackendError::Unavailable("offline".into())),
                BackendResult::Moved(theirs) if id.as_str() == "bc-a" => {
                    Err(BackendError::Precondition {
                        id: id.clone(),
                        theirs: theirs.clone(),
                    })
                }
                BackendResult::Moved(_) => Ok(Applied::AlreadyDone),
            }
        }
    }

    #[tokio::test]
    async fn apply_commits_local_row_and_outbox_without_backend() {
        let mut store = MemoryStore::default();
        store.issues.insert(
            BeadId::new("bc-a").unwrap(),
            CachedIssue {
                row: issue("bc-a", "1"),
                base_revision: Some(Revision("7".into())),
            },
        );
        let row = issue("bc-a", "2");
        let seq = Writes::apply(
            &mut store,
            BeadId::new("bc-a").unwrap(),
            AcceptedWrite {
                row: row.clone(),
                write: close("bc-a", "7"),
                references: vec![],
            },
        );
        assert_eq!(seq, 1);
        assert_eq!(store.issues[&BeadId::new("bc-a").unwrap()].row, row);
        assert_eq!(store.outbox.len(), 1);
        assert_eq!(store.outbox[0].state, EntryState::Pending);
    }

    #[test]
    fn minted_id_is_stable_and_advances_after_collision() {
        let expected = mint_id("bc", "title", "desc", "me", 42, |_| false).unwrap();
        let mut calls = 0;
        let after_collision = mint_id("bc", "title", "desc", "me", 42, |_| {
            calls += 1;
            calls == 1
        })
        .unwrap();
        assert_ne!(expected, after_collision);
        assert_eq!(calls, 2);
    }

    #[test]
    fn local_create_reference_records_an_after_edge() {
        let req: v0::CreateIssueRequest = serde_json::from_value(
            serde_json::json!({"actor":"me","title":"created","issue_type":"task"}),
        )
        .expect("create request");
        let created = BeadId::new("bc-created").unwrap();
        let linked = BeadId::new("bc-linked").unwrap();
        let mut store = MemoryStore::default();
        Writes::apply(
            &mut store,
            created.clone(),
            AcceptedWrite {
                row: issue("bc-created", "1"),
                write: Write::create(req),
                references: vec![],
            },
        );
        Writes::apply(
            &mut store,
            linked,
            AcceptedWrite {
                row: issue("bc-linked", "2"),
                write: close("bc-linked", "1"),
                references: vec![created],
            },
        );
        assert_eq!(store.outbox[1].after, BTreeSet::from([1]));
    }

    #[tokio::test]
    async fn offline_write_then_revision_conflict_keeps_both_rows() {
        let offline = PrototypeBackend(BackendResult::Offline);
        let moved = PrototypeBackend(BackendResult::Moved(Box::new(issue("bc-a", "8"))));
        let mut store = MemoryStore::default();
        store.issues.insert(
            BeadId::new("bc-a").unwrap(),
            CachedIssue {
                row: issue("bc-a", "1"),
                base_revision: Some(Revision("7".into())),
            },
        );
        Writes::apply(
            &mut store,
            BeadId::new("bc-a").unwrap(),
            AcceptedWrite {
                row: issue("bc-a", "2"),
                write: close("bc-a", "7"),
                references: vec![],
            },
        );
        let report = push_once(&mut store, &offline, &ProjectRef::local(None)).await;
        assert_eq!(report.deferred, 1);
        assert_eq!(store.outbox[0].state, EntryState::Pending);
        let report = push_once(&mut store, &moved, &ProjectRef::local(None)).await;
        assert_eq!(report.conflicts, 1);
        assert_eq!(store.conflicts[0].ours.revision, "2");
        assert_eq!(store.conflicts[0].theirs.revision, "8");
        assert_eq!(
            store.issues[&BeadId::new("bc-a").unwrap()].row.revision,
            "2"
        );
        assert!(keep_ours(&mut store, 1));
        assert_eq!(
            store.issues[&BeadId::new("bc-a").unwrap()].base_revision,
            Some(Revision("8".into()))
        );
    }

    #[tokio::test]
    async fn hook_error_does_not_stop_other_issue_delivery() {
        let backend = PrototypeBackend(BackendResult::Moved(Box::new(issue("bc-a", "8"))));
        let mut store = MemoryStore::default();
        for (id, rev) in [("bc-a", "7"), ("bc-b", "3")] {
            store.issues.insert(
                BeadId::new(id).unwrap(),
                CachedIssue {
                    row: issue(id, "2"),
                    base_revision: Some(Revision(rev.into())),
                },
            );
            Writes::apply(
                &mut store,
                BeadId::new(id).unwrap(),
                AcceptedWrite {
                    row: issue(id, "3"),
                    write: close(id, rev),
                    references: vec![],
                },
            );
        }
        let report = push_once_with_hook(&mut store, &backend, &ProjectRef::local(None), |_| {
            Err("hook failed")
        })
        .await;
        assert_eq!(
            report,
            PushReport {
                pushed: 1,
                conflicts: 1,
                refused: 0,
                deferred: 0
            }
        );
        assert_eq!(store.outbox[1].state, EntryState::Confirmed);
    }
}
