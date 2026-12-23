# Requirement: Conflicts stored as base, ours and theirs

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1112: Conflicts stored as base, ours and theirs

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- For each conflict, the cache MUST store base, ours and theirs, with base absent for a conflicted create.
- The cache MUST keep both versions until the conflict is resolved.
- A resolution MUST choose ours, theirs or a merged row.


### Rationale

A failed revision precondition exposes a local version and a bd version for resolution. A local create has no common prior row, so its base is absent. Outbox changes upon resolution are specified by REQ-BDC-1122.


### Success Criteria

**Acceptance Criteria:**

- [ ] A revision-precondition conflict stores base, ours and theirs; a create collision stores ours and theirs with base absent.
- [ ] Both versions remain available before resolution.
- [ ] A resolution selects ours, theirs or a merged row.
