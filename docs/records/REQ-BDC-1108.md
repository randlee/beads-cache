# Requirement: /v0 writes commit locally without contacting bd

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-23  
**Owner:** arch-bdc  

---

## REQ-BDC-1108: /v0 writes commit locally without contacting bd

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- Every admitted cached /v0 write MUST be committed to the local store.
- The daemon MUST answer an admitted cached /v0 write without contacting bd.
- An admitted cached /v0 write's outbox entry MUST be inserted in the same transaction as the write.

### Rationale

Cached writes are acknowledged independently of bd connectivity. Committing each cached write with its outbox entry preserves the work for later delivery. Forwarded writes belong to REQ-BDC-1126 and are outside these cached-write duties.

### Success Criteria

**Acceptance Criteria:**

- [ ] An admitted request to a cached write operation leaves its write in the local store.
- [ ] With bd unavailable or its responses withheld by a controlled adapter, an admitted cached write receives its local answer without a bd call.
- [ ] The local write and its outbox entry commit together; failure before commit leaves neither committed.
- [ ] Requests refused with 400, 404 or 409 are outside admission and leave local write and outbox state unchanged.
