# Decision: Local source of truth with a transactional outbox

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  
**Decision Date:** 2026-12-22  

---

## ADR-BDC-1103: Local source of truth with a transactional outbox

**Status:** Approved  

### Context

bd is slow, and VPN or Wi-Fi connections can drop. Cached operations need to continue without waiting on bd, while an acknowledged cached write must survive a crash. The write path must distinguish those local guarantees from operations forwarded to bd.

### Decision

Use the cache as the local source of truth for cached operations (REQ-BDC-1106). Commit each cached write to the local store and its durable outbox in the same transaction; the pusher delivers that write to bd. A write forwarded under REQ-BDC-1126 executes at bd without a local commit or outbox entry, as REQ-BDC-1127 specifies.

### Rationale

Local completion lets cached operations proceed despite bd latency or a dropped connection. Committing the durable outbox with the cached write preserves that write across a crash. The forwarded path leaves uncached writes with bd instead of recording them as cached writes.

### Consequences

**Positive:**

- Cached reads and writes answer without waiting on bd and keep working when the VPN or Wi-Fi drops.
- An acknowledged cached write survives a crash because its outbox entry commits with it.

**Negative:**

- bd sees local writes late, so other bd users read stale data until the pusher delivers them.
- The cache can diverge from bd, creating conflicts that someone must resolve.
- The durable outbox, pusher and conflict tables are code and storage the cache must own and test.

### Alternatives Considered

#### Alternative 1: Write-through to bd

**Why Rejected:**

It makes cached writes wait on bd.

#### Alternative 2: Queue outside the transaction

**Why Rejected:**

A crash can lose a write whose queue entry was not committed with it.
