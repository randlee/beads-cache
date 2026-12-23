# Requirement: Registering and removing a named scope

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-23  
**Last Updated:** 2026-12-23  
**Owner:** arch-bdc  

---

## REQ-BDC-1124: Registering and removing a named scope

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- The cache MUST register a scope with a `<db>@<branch>/<custom>` name and a set of bd queries.
- A CLI command MUST remove a registered scope.
- After a scope is removed, the cache MUST drop each bead it held once that bead has no pending outbox entry and no open conflict, unless another registered scope holds it.


### Rationale

A registered scope names its database, branch and query set. Removing the registration releases its beads only after their work is complete and no other registered scope holds them.


### Success Criteria

**Acceptance Criteria:**

- [ ] Register a scope and inspect its database/branch/custom name and its set of bd queries.
- [ ] Remove a registered scope through a CLI command and inspect that the registration is absent.
- [ ] After removal, a bead held by no other registered scope is dropped once it has neither a pending outbox entry nor an open conflict.
- [ ] A bead remains stored while another registered scope holds it or while it has pending work or an open conflict.
