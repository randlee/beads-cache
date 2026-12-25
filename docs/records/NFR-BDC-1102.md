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

- After a daemon crash and restart, the local store MUST contain every acknowledged cached write with its outbox entry in its preserved state.
- After restart, the daemon MUST process each outbox entry under REQ-BDC-1109's delivery rules for its preserved state.

### Rationale

Cached writes are acknowledged independently of bd connectivity. Recovery keeps the acknowledged local change and its existing delivery state, rather than treating every retained entry as a new pending delivery. REQ-BDC-1109 governs resumed delivery; forwarded writes are outside this local durability guarantee.

### Success Criteria

**Acceptance Criteria:**

- [ ] After a controlled crash and restart, each acknowledged cached write remains in the local store and its outbox entry retains its pre-crash state.
- [ ] Restarted delivery sends pending entries only when REQ-BDC-1109 permits them.
- [ ] Restarted delivery never sends retained refused or conflict entries again.
