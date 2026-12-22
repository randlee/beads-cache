# Requirement: MVP operation set; unimplemented operations answer bd's 404

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1106: MVP operation set; unimplemented operations answer bd's 404

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- `GET /v0/beads/context` MUST list exactly these capabilities: ready.list, blocked.list, issues.list, issues.query, issues.get, issues.create, issues.update, issues.close, issues.reopen, issues.addComment, dependencies.list, dependencies.add, issues.claim, issues.release, issues.heartbeat.
- `GET /v0/beads/context` MUST omit any `/v0` operation the daemon does not implement from its capabilities.
- A request to a `/v0` operation the daemon does not implement MUST receive bd's 404 problem body.

### Rationale

ANC-007 and plan §3.6 define the MVP capability advertisement and the response for operations the daemon does not implement. The capability list identifies the served operation boundary for clients.

### Success Criteria

**Acceptance Criteria:**

- [ ] The capabilities in the `GET /v0/beads/context` response equal the named set of fifteen capability names.
- [ ] A chosen `/v0` operation that the daemon does not implement is absent from the context response capabilities.
- [ ] A request to that unimplemented operation receives bd's 404 problem body.
