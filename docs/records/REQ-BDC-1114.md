# Requirement: Ready and blocked computed at read time

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1114: Ready and blocked computed at read time

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- The ready and blocked answers MUST be computed at read time from issues and dependencies.

**MUST NOT statements:**

- The store MUST NOT keep materialized ready or blocked state.

### Rationale

ANC-017 specifies how ready and blocked answers are produced and excludes materialized ready or blocked state from the store.

### Success Criteria

**Acceptance Criteria:**

- [ ] A ready or blocked read computes its answer from the controlled issue and dependency rows supplied for that read.
- [ ] Inspection of the store schema and persistence paths finds no materialized ready or blocked state.
