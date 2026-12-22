# Requirement: /v0 writes commit locally without contacting bd

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1108: /v0 writes commit locally without contacting bd

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- Every /v0 write MUST be committed to the local store.
- The daemon MUST answer a /v0 write without contacting bd.
- A /v0 write’s outbox entry MUST be inserted in the same transaction as the write.

### Rationale

ANC-012 and plan.md §3.3 require local commitment and an outbox entry without contacting bd when acknowledging a /v0 write. REQ-BDC-1106 identifies the supported write operations.

### Success Criteria

**Acceptance Criteria:**

- [ ] For each accepted /v0 write, inspect the local store for its committed change.
- [ ] Observe that answering an accepted /v0 write makes no contact with bd.
- [ ] Inspect transaction evidence to verify that the write and its outbox entry were committed in the same transaction.