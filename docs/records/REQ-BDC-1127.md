# Requirement: Forwarded writes leave no local row or outbox entry

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-23  
**Last Updated:** 2026-12-23  
**Owner:** arch-bdc  

---

## REQ-BDC-1127: Forwarded writes leave no local row or outbox entry

**Status:** Approved  

### Requirement Statement

**MUST NOT statements:**

- A forwarded write MUST NOT be committed to the local store.
- A forwarded write MUST NOT be queued in the durable outbox.


### Rationale

A forwarded write is handled by bd rather than the cached-write persistence path. Its effect reaches the cache through the ordinary pull described by REQ-BDC-1111; this explains the path and imposes no separate refresh obligation.


### Success Criteria

**Acceptance criteria:**

- [ ] Handling a controlled forwarded write does not apply that write to the local store.
- [ ] Handling a controlled forwarded write leaves no durable outbox record queuing that write.
