# Requirement: Local writes and durable delivery

**Status:** Proposed  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** beads-cache maintainers  

---

## REQ-BDC-1105: Local writes and durable delivery

**Status:** Proposed  

### Requirement Statement

**MUST statements:**

- The daemon MUST commit each local change and its durable outbox entry in the same transaction.
- The daemon MUST return the write result after the local commit without waiting for bd to accept the change.
- The daemon MUST push eligible outbox changes to bd in per-issue commit order.
- For eligible outbox changes deferred because bd is unavailable, the daemon MUST retry delivery until bd accepts them or returns a refusal or precondition failure.

### Rationale

Source: ANC-E13. The owner's words are "No, bd is too slow. We become source of truth locally" and "Cache allows us to work if server vpn drops or WiFi flakey." Local completion keeps writes available without a working connection to bd; the durable outbox carries those changes to bd afterward. Phase E plan §3.3 and task E2.2 clarify the delivery order as strict per-issue commit order. Plan §3.3 resolves cross-issue delivery dependencies: each entry depends on pending creates of locally created issues it references through a dependency-add target, a create's parent or dependencies, or a child ID. Those dependencies keep an entry pending until every prerequisite create is confirmed, including when a prerequisite enters conflict or refusal. The eligibility condition preserves this order without asserting independence between different issues. ANC-E16 and plan §3.3 qualify ANC-E13: only unavailable deferrals are automatically retried. A refused or precondition-failed write is retained with base, ours and theirs for resolution, rather than retried automatically; the full conflict lifecycle is outside this initial record.

### Success Criteria

A controlled backend and local transaction observations establish the local completion, durability and delivery behaviour.

**Acceptance Criteria:**

- [ ] A locally committed change has its corresponding durable outbox entry in the same transaction.
- [ ] With bd acceptance withheld by a controlled backend, a locally committed write returns its result.
- [ ] A controlled backend observes eligible changes to the same issue delivered in their local commit order; a change referencing a locally created issue remains pending until that issue's create is confirmed.
- [ ] A controlled backend that reports unavailable and later accepts a change observes retries until acceptance; a refusal or precondition failure ends automatic retries.
