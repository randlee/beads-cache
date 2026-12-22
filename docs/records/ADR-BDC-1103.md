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

bd is slow, and VPN or Wi-Fi connections can drop. Reads and writes need to continue without waiting on bd or a working connection.

### Decision

The cache is the local source of truth, with writes committed to the local store. A durable outbox committed in the same transaction as each write delivers that write to bd.

### Rationale

ANC-012 makes local completion independent of bd latency and connectivity. Write-through to bd was rejected because it blocks on bd. A queue outside the write transaction was rejected because it can lose writes on a crash.

### Consequences

**Positive:**

- Reads and writes answer without waiting on bd and continue working when the VPN or Wi-Fi drops.
- An acknowledged write survives a crash because its outbox entry commits with it.

**Negative:**

- bd sees local writes late, so other bd users read stale data until delivery.
- The cache can diverge from bd, creating conflicts that someone must resolve.
- The durable outbox, its delivery code and conflict tables are code and storage the cache must own and test.
