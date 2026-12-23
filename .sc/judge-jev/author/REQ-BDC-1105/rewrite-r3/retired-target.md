# Requirement: One mount root per Dolt database; one daemon per bd/Dolt server

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1105: One mount root per Dolt database; one daemon per bd/Dolt server

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- Each Dolt database MUST be served under its own mount root `/db/<name>`, behaving as one `bd serve` project.
- A request whose `Bd-Project-Id` header names a different project MUST be refused with bd's problem body containing code `invalid_argument` and reason `project_mismatch`.
- Exactly one daemon process, on one loopback port, MUST serve every Dolt database of one bd/Dolt server.

### Rationale

ANC-006 and ANC-016 map each Dolt database to its own bd serve project while one daemon serves the databases of one bd/Dolt server. The pinned bd 1.4.2 project-mismatch response distinguishes its invalid_argument code from its project_mismatch reason.

### Success Criteria

**Acceptance Criteria:**

- [ ] Each Dolt database is served at its own `/db/<name>` mount root as one bd serve project.
- [ ] A request whose Bd-Project-Id names a different project receives bd's problem body with code invalid_argument and reason project_mismatch.
- [ ] One daemon process on one loopback port serves every database of the configured bd/Dolt server.