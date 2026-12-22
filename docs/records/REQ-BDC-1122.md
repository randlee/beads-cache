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

- Resolving a conflict MUST set its outbox entry to state `resolved`.
- After a conflict is resolved, each later pending outbox entry for that issue MUST be sent with theirs' revision as its expected revision.

### Rationale

ANC-012, ANC-014 and plan §3.3 define what conflict resolution does to the outbox. This record requires the resolved state transition and the expected revision used for later pending entries. REQ-BDC-1112 keeps the local version and governs the choice of ours, theirs or a merged row; REQ-BDC-1109 governs delivery order.

### Success Criteria

**Acceptance Criteria:**

- [ ] A controlled conflict resolution leaves its outbox entry in state resolved.
- [ ] After that resolution, a controlled delivery of a later pending entry for the same issue supplies the stored theirs revision as the expected revision.