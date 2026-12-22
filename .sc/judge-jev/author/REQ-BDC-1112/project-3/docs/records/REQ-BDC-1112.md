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
- A conflict resolution MUST choose ours, theirs or a merged row as its result.


### Rationale

ANC-014 and plan §3.3 require a recorded collision to preserve both versions until resolution chooses a result. This record covers recording, retention and resolution selection. REQ-BDC-1122 governs the effects of resolution on the outbox.


### Success Criteria

**Acceptance Criteria:**

- [ ] A controlled collision between a local write and a bd change produces base, ours and theirs rows.
- [ ] Reading the unresolved conflict returns both colliding versions.
- [ ] Each resolution selects ours, theirs or a merged row as its result.
