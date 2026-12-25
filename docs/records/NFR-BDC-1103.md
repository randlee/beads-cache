# Requirement: Deterministic tests

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## NFR-BDC-1103: Deterministic tests

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- Tests MUST drive logic with controlled inputs without sleeps, real time, races, event-loop ordering or load.
- Each test MUST pass the same way on every run.


### Rationale

The phase intent and owner rule require deterministic tests. Controlled inputs keep test behavior independent of scheduling and host load. This record follows the new-record authoring process in ANC-019.


### Success Criteria

**Acceptance Criteria:**

- [ ] Inspect each test's drivers and verify that they are controlled inputs with no sleep, real-time, race, event-loop-ordering or load dependency.
- [ ] Review each test's controlled-input execution and verify that its passing behavior is the same on every run.
