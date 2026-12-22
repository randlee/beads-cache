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

- For every `/v0` write, the daemon MUST commit the write and its outbox entry in one transaction in the local store.
- The daemon MUST return the response to each `/v0` write without contacting bd while handling that write.

### Rationale

ANC-012 and phase E plan §3.3 make the local store the acknowledgement boundary. Committing the write and the outbox entry in the same transaction preserves the source promise that delivery work is recorded with the local write. Returning the response without contacting bd permits local completion when bd is unavailable.

### Success Criteria

**Acceptance Criteria:**

- [ ] A controlled `/v0` write records its local change and outbox entry in the same transaction.
- [ ] The controlled transaction failure case leaves neither the local change nor its outbox entry committed.
- [ ] A controlled write handler returns the write response with zero bd calls throughout handling of the write.
