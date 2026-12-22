### 3.3 Writes and the outbox (ANC-E13)

```rust
// crates/service/src/write.rs
pub struct Writes<S> { store: S, ids: LocalIds, clock: Arc<dyn Clock> }

impl<S: Transactional + Send + Sync> Writes<S> {
    /// Applies `w` to the local row and enqueues it, in one transaction.
    /// Returns the bd-shaped response the /v0 handler serialises.
    pub async fn apply(&self, db: &DbName, w: LocalWrite) -> Result<v0::Issue, WriteError> {
        let now = self.clock.now();
        let ids = self.ids.clone();
        self.store.transaction(move |tx| Box::pin({
            let w = w.clone(); let ids = ids.clone(); let db = db.clone();
            async move {
                let (row, wire) = w.apply_local(tx, &db, &ids, now).await?; // bd's rules, local
                OutboxRow::pending(&db, &row.id, &wire, now).insert(tx).await?;
                Ok(row.into_wire())
            }
        })).await.map_err(WriteError::from)
    }
}
```

`apply_local` enforces locally the same 409 rules bd would, so stock bd clients see bd's own problems: `already_claimed`, `not_closable`, `dependency_cycle`, `precondition_failed` on a client `expected_version`. A local 409 never reaches the outbox.

The pusher is one task per database, triggered by enqueue and by sc-cron:

```rust
// crates/service/src/push.rs
pub async fn push_once<S, B>(store: &S, be: &B, db: &DbName, clock: &dyn Clock) -> Result<PushReport, PushError>
where S: Transactional + Reader<OutboxRow>, B: Backend + ?Sized {
    let mut report = PushReport::default();
    // Strict per-issue order; a blocked issue stops only its own queue.
    for entry in OutboxRow::pending_heads(store, db).await? {
        match be.apply(&db.project(), &entry.write, Deadline::after(clock, PUSH_CALL)).await {
            Ok(applied)                                   => { entry.confirm(store, applied).await?; report.pushed += 1 }
            Err(BackendError::Precondition { theirs, .. }) => { entry.to_conflict(store, *theirs, clock.now()).await?; report.conflicts += 1 }
            Err(BackendError::Refused { problem, .. })     => { entry.to_refused(store, *problem).await?; report.refused += 1 }
            Err(BackendError::Unavailable(_))              => { entry.bump(store).await?; report.deferred += 1; break } // offline: stop
        }
    }
    Ok(report)
}
```

Cross-issue order: `Writes::apply` records, in the same transaction, an `after` edge from the new entry to the pending `Create` of every locally created issue it references. References are a `DepAdd` target, a create's `parent_id` and `dependencies`, and a child id `parent.N`. `pending_heads` yields an entry only when it heads its issue's queue and every `after` entry is confirmed. If an `after` entry ends `conflict` or `refused`, its dependants stay pending and are listed with it in `bdc cache outbox`; nothing is sent that bd would refuse as `not_found`. A bd `not_found` is never reinterpreted as retryable, so real refusals stay visible. (Gap raised by bcs, 2026-12-22.)

When `to_conflict` or `to_refused` runs, it writes a `cache_conflicts` row (base from `cache_issue_base`, ours = the local row, theirs = bd's row). The local row stays as served, because the agent decides. Writing the row emits a `Conflict` event to the hook (§3.5).
