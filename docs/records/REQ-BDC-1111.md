# Requirement: Cache holds scope members plus their blockers

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1111: Cache holds scope members plus their blockers

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- A bead stored in the cache MUST be a member of a configured scope or block such a member, directly or transitively.

### Rationale

ANC-013 and Phase E plan section 4, wave 2, limit the stored set to configured scope members and their direct or transitive blockers. A bead unrelated to every configured scope member is outside this set.

### Success Criteria

**Acceptance Criteria:**

- [ ] For a configured scope member A, direct blocker B, transitive blocker C, and unrelated bead D, a stored set containing only A, B and C satisfies the membership constraint.
- [ ] A stored set containing D, when D is neither a configured scope member nor a direct or transitive blocker of one, violates the membership constraint.
