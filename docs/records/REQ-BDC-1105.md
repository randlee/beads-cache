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

- The daemon MUST serve each Dolt database under its own `/db/<name>` mount root as one `bd serve` project.
- For a request whose `Bd-Project-Id` names a different project, the daemon MUST refuse the request with problem code `project_mismatch`.
- For each bd/Dolt server, the daemon MUST serve all of its Dolt databases in exactly one process on one loopback port.

### Rationale

ANC-006 assigns each Dolt database its own mount root and project identity check. ANC-016 requires one daemon process and one loopback port for all databases of one bd/Dolt server. These three obligations describe how databases are addressed and served by that daemon.

### Success Criteria

**Acceptance Criteria:**

- [ ] Each configured Dolt database is served at its own `/db/<name>` mount root as one `bd serve` project.
- [ ] A request naming a different project in `Bd-Project-Id` is refused with problem code `project_mismatch`.
- [ ] The daemon topology for each bd/Dolt server has one process and one loopback port serving all of that server's Dolt databases.
