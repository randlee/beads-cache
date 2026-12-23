# Requirement: Cache holds registered scopes' beads and their blockers until the scope is removed

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-23  
**Owner:** arch-bdc  

---

## REQ-BDC-1111: Cache holds registered scopes' beads and their blockers until the scope is removed

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- A pull MUST store every bead returned by a registered scope’s queries on that scope’s Dolt branch and every bead in its offline read closure.
- The cache MUST retain a bead stored for a registered scope while that scope remains registered, even after its queries stop returning the bead, unless bd reports the bead deleted.
- When bd reports a bead deleted, the cache MUST remove that bead unless it has a pending outbox entry or an open conflict.
- While a bead has a pending outbox entry or an open conflict, the cache MUST retain that bead.

### Rationale

Registered scopes retain their acquired rows after query membership changes, so closing a bead does not lose it from the cache. Reported deletion and pending work have distinct retention rules.

### Success Criteria

**Acceptance Criteria:**

- [ ] A pull on a registered scope’s Dolt branch stores each query-returned bead and its transitive blockers, ancestors and waits-for gate children.
- [ ] After bd closes a stored bead and the scope’s queries stop returning it, the bead remains stored with its closed state while the scope stays registered.
- [ ] A bead bd reports deleted is removed when it has no pending outbox entry and no open conflict.
- [ ] A reported-deleted bead with pending work remains stored until bd confirms its write or its conflict is resolved.
