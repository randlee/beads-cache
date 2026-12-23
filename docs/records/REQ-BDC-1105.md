# Requirement: One mount root per Dolt database and branch; one daemon per bd/Dolt server

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-23  
**Owner:** arch-bdc  

---

## REQ-BDC-1105: One mount root per Dolt database and branch; one daemon per bd/Dolt server

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- Each Dolt branch of each Dolt database MUST be served as one bd serve project at its branch mount roots.
- Each request MUST be confined to the Dolt branch named by its mount root.
- Except for healthz and context, the daemon MUST refuse a request whose present Bd-Project-Id names a different project with bd's problem body containing code invalid_argument and reason project_mismatch.
- Exactly one daemon process MUST serve every database and branch of one bd/Dolt server through one loopback port.

### Rationale

Separate branch mounts let users of one database work on different Dolt branches. The default branch also has the database-only mount alias. Project-header checking protects the project addressed by a request, while one daemon serves the server's databases and branches.

### Success Criteria

**Acceptance Criteria:**

- [ ] For each database and branch, /db/<db>@<branch> serves its project; /db/<db> serves that database's default branch project.
- [ ] Requests through two branch mounts of one database access only their respective branches.
- [ ] A present mismatched Bd-Project-Id on a non-exempt request receives code invalid_argument and reason project_mismatch; an absent header, healthz and context bypass this check.
- [ ] One daemon process on one loopback port serves all databases and branches of one bd/Dolt server.
