# Requirement: Outbox entries after a conflict is resolved

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1122: Outbox entries after a conflict is resolved

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- Resolving a conflict MUST set its outbox entry to state `resolved` with its payload unchanged.
- After a conflict is resolved, each later pending outbox entry for that issue MUST be sent with theirs' revision as its expected revision.

### Rationale

ANC-012, ANC-014 and plan §3.3 define the outbox effects of conflict resolution. Resolving the conflict preserves the entry's payload while moving it to resolved, so later delivery can proceed under REQ-BDC-1109. REQ-BDC-1112 governs the choice of ours, theirs or a merged row; this record governs the retained entry and the revision used for later pending entries.

### Success Criteria

**Acceptance Criteria:**

- [ ] A controlled conflict resolution leaves its outbox entry in state resolved with the same payload value it held before resolution.
- [ ] After that resolution, a controlled delivery of a later pending entry for the same issue supplies the stored theirs revision as the expected revision.