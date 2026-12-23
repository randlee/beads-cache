# Requirement: Offline claims stand locally; a later refusal is not a conflict

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1123: Offline claims stand locally; a later refusal is not a conflict

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- An admitted /v0 claim made while bd is unreachable MUST be answered as successful from the local store.
- When bd later refuses an admitted /v0 claim made while bd was unreachable, the cache MUST set the claim’s outbox entry to state `resolved`.
- When bd refuses an admitted /v0 claim made while bd was unreachable and still holds the issue, the cache MUST replace the local issue row with bd’s current row.
- When bd refuses an admitted /v0 claim made while bd was unreachable with `404 not_found`, the cache MUST remove the local issue row unless the issue has a pending outbox entry or an open conflict.

### Rationale

ANC-012 and owner decision D-1 establish that an admitted offline claim stands locally: “if claim succeeds offline, we move on.” A later refusal resolves the entry. REQ-BDC-1112 explains why that refusal is not a conflict; REQ-BDC-1109 governs release of later entries. A 404 refusal reports a bd deletion, subject to REQ-BDC-1111’s retention rule for pending work and open conflicts.

### Success Criteria

**Acceptance Criteria:**

- [ ] With bd unreachable, an admitted /v0 claim returns success from the local store.
- [ ] After bd refuses that claim, its outbox entry has state resolved.
- [ ] If bd still holds the issue when it refuses the claim, the local issue row equals bd’s current row.
- [ ] If bd refuses the claim with 404 not_found, the local issue row is removed when there is no remaining pending outbox entry or open conflict; it remains while either retention condition holds.
