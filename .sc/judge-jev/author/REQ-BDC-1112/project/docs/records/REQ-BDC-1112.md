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

- When a local write and a bd change to the same issue collide, the cache MUST store base, ours and theirs rows as Dolt does.
- The cache MUST keep both versions until the conflict is resolved.
- A conflict resolution MUST select its result from ours, theirs or a merged row.


### Rationale

ANC-014 and plan §3.3 preserve the local and bd versions of a collision so resolution chooses a version or a merged result. The three duties cover recording, retention and selection during resolution of the same write collision.


### Success Criteria

**Acceptance Criteria:**

- [ ] A controlled local/bd collision produces base, ours and theirs rows in the conflict representation.
- [ ] Before resolution, reading the conflict returns both colliding versions.
- [ ] Resolving with ours, theirs or a merged row selects that row as the result.
