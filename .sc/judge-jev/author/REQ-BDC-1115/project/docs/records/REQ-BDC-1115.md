# Requirement: sc-beads backend trait: async, sync behind a feature

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1115: sc-beads backend trait: async, sync behind a feature

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- `sc-beads` MUST define the backend trait with methods `context`, `list_scope`, `get_many`, `dependencies` and `apply`.
- The backend trait methods MUST be async on Tokio by default.
- The blocking variant of the backend trait MUST be gated by the Cargo feature `sync`.

### Rationale

ANC-009, ANC-010 and plan §3.1 establish the shared backend trait and its async default with a feature-gated blocking variant. The feature name follows sc-storage. Publication and use by beads-cache and btit are context recorded by ADR-BDC-1106, rather than additional obligations in this record.

### Success Criteria

**Acceptance Criteria:**

- [ ] Inspecting the backend trait in sc-beads finds the method names context, list_scope, get_many, dependencies and apply.
- [ ] Inspecting the default backend trait declarations finds async methods using Tokio.
- [ ] Building sc-beads with the sync feature exposes the blocking trait variant; building without sync does not expose it.
