# Requirement: Acknowledged writes survive a crash

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## NFR-BDC-1102: Acknowledged writes survive a crash

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- After a daemon crash and restart, the local store MUST contain every acknowledged write with its outbox entry in its preserved state.
- After restart, the daemon MUST process each outbox entry under REQ-BDC-1109's delivery rules for its preserved state.

### Rationale

ANC-012 and plan §3.3 require acknowledged local writes to survive a daemon crash together with their outbox state. Recovery preserves delivery state rather than converting every acknowledged write into a new pending delivery. REQ-BDC-1109 governs resumed delivery: pending entries follow its rules, while refused or conflict entries are not sent again.

### Success Criteria

**Acceptance Criteria:**

- [ ] With a controlled crash and restart, every acknowledged write remains in the local store and its outbox entry retains its pre-crash state.
- [ ] After restart, controlled pending outbox entries are delivered according to REQ-BDC-1109's prerequisite and retry rules.
- [ ] After restart, controlled refused and conflict outbox entries are never sent again.
