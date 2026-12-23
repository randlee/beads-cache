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
- For the `Bd-Project-Id` check, the daemon MUST refuse a request with bd's problem body containing code `invalid_argument` and reason `project_mismatch` exactly when a request other than `healthz` or `context` supplies a header naming a different project.
- Exactly one daemon process, on one loopback port, MUST serve every Dolt database of one bd/Dolt server.


### Rationale

Each database is a separate bd project while one daemon serves the databases of a bd/Dolt server. The project check follows bd's exemptions: healthz, context and requests without the header pass that check.


### Success Criteria

**Acceptance Criteria:**

- [ ] Requests for two databases use distinct `/db/<name>` mount roots.
- [ ] A mismatching `Bd-Project-Id` on a checked request yields `invalid_argument` with reason `project_mismatch`; the same header on `healthz` or `context` passes the check, as does an absent header.
- [ ] One daemon process and one loopback port serve every database of one bd/Dolt server.
