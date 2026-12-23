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

- Each Dolt database MUST be served as one `bd serve` project whose mount root is `/db/<name>`.
- Except for `healthz` and `context`, the daemon MUST refuse a request with bd's problem body containing code `invalid_argument` and reason `project_mismatch` when its `Bd-Project-Id` header is present and names a different project.
- Exactly one daemon process MUST serve all Dolt databases of one bd/Dolt server through one loopback port.


### Rationale

Each database has its own project mount while the databases of one bd/Dolt server share the daemon. The header check follows bd: requests without Bd-Project-Id pass, and healthz and context are exempt.


### Success Criteria

**Acceptance Criteria:**

- [ ] Each database is exposed as a bd serve project at `/db/<name>`.
- [ ] A request with a header naming another project receives `invalid_argument` and reason `project_mismatch`; the check permits an absent header and exempts healthz and context.
- [ ] All databases of one bd/Dolt server are served by exactly one daemon process on one loopback port.
