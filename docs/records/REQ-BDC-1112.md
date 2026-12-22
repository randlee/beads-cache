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

- For each conflict, the cache MUST store base, ours and theirs rows as Dolt does.
- The cache MUST keep both versions until the conflict is resolved.
- A conflict resolution MUST choose ours, theirs or a merged row as its result.

### Rationale

ANC-014 and plan §3.3 require Dolt-shaped recording, retention and resolution of failed-precondition conflicts. A claim carries no expected revision, so a refused claim is not a conflict; REQ-BDC-1123 governs that case. REQ-BDC-1122 governs the outbox effects of resolving a conflict.

### Success Criteria

**Acceptance Criteria:**

- [ ] A failed revision precondition, including a create whose id bd already holds under REQ-BDC-1110, produces base, ours and theirs rows.
- [ ] Reading an unresolved conflict returns both versions.
- [ ] A resolution selects ours, theirs or a merged row.