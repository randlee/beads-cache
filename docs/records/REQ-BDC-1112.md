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
- For each conflict, the cache MUST retain its refused outbox entry in state `conflict` until that conflict is resolved under REQ-BDC-1122.

### Rationale

A conflict includes a failed revision precondition, a create whose id bd already holds, and a queued claim refused while the issue still exists in bd. Claims carry no expected revision. A local create has no common prior row, so its base is absent. The conflicted write’s outbox entry remains available for resolution; REQ-BDC-1122 specifies its transition to resolved.


### Success Criteria

- [ ] A failed revision precondition stores base, ours and theirs.
- [ ] A create collision stores ours and theirs with base absent.
- [ ] A refused queued claim for an issue that still exists in bd stores base, ours and theirs.
- [ ] Both versions remain available until resolution.
- [ ] A resolution selects ours, theirs or a merged row.
- [ ] Each conflicted write’s refused outbox entry remains stored in state conflict until its conflict is resolved under REQ-BDC-1122.
