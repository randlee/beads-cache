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

- `GET /v0/beads/context` MUST list exactly these capabilities: `ready.list`, `blocked.list`, `issues.list`, `issues.query`, `issues.get`, `issues.create`, `issues.update`, `issues.close`, `issues.reopen`, `issues.addComment`, `dependencies.list`, `dependencies.add`, `issues.claim`, `issues.release`, `issues.heartbeat`, `project.enforce`.
- A `/v0` operation the daemon does not implement MUST be absent from the capabilities listed by `GET /v0/beads/context`.
- A request to a `/v0` operation the daemon does not implement MUST receive bd's 404 problem body.

### Rationale

ANC-007 and plan §3.6 define the advertised capabilities and the response to an unimplemented operation. project.enforce is advertised because the daemon refuses a mismatched Bd-Project-Id under REQ-BDC-1105; it does not add a separate HTTP operation.

### Success Criteria

**Acceptance Criteria:**

- [ ] GET /v0/beads/context lists exactly the sixteen named capabilities, including project.enforce.
- [ ] An unimplemented /v0 operation is absent from the returned capability list.
- [ ] A request to an unimplemented /v0 operation receives bd's 404 problem body.