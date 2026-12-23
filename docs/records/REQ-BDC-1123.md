# Requirement: Offline claims stand locally; a later refusal is a claim conflict

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-23  
**Owner:** arch-bdc  

---

## REQ-BDC-1123: Offline claims stand locally; a later refusal is a claim conflict

**Status:** Approved  

### Requirement Statement

**MUST statements:**

1. When bd is unreachable, the daemon MUST answer an admitted /v0 claim as successful from the local store.
2. If bd later refuses that claim while the issue still exists in bd, the daemon MUST record the refusal as a conflict under REQ-BDC-1128.
3. If bd later refuses that claim with HTTP 404 `not_found` because the issue was deleted in bd, the daemon MUST set the claim’s outbox entry to resolved.
4. After setting that outbox entry to resolved, the daemon MUST remove the local issue row as a bd deletion under REQ-BDC-1111 (3), subject to its guard for pending outbox entries and open conflicts.

### Rationale

An offline claim succeeds locally. A later refusal while the issue still exists follows the claim-conflict path of REQ-BDC-1128 and the resolution boundary of REQ-BDC-1122. A refusal caused by deletion instead resolves the outbox entry before the guarded removal of the local issue row.

### Success Criteria

- An admitted claim is answered successfully from the local store while bd is unreachable.
- A later refusal while the issue exists is recorded as a conflict under REQ-BDC-1128.
- A deletion-related 404 refusal leaves the claim’s outbox entry resolved.
- Local issue-row removal then follows REQ-BDC-1111 (3), including its pending-entry and open-conflict guard.
