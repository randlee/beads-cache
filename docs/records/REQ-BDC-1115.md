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

- The sc-beads crate MUST define the backend trait with methods `context`, `list_page`, `get_many`, `dependencies` and `apply`.
- The backend trait’s methods MUST be async (tokio) by default.
- A blocking variant of the backend trait MUST exist only when the Cargo feature `sync` is enabled, as in sc-storage.

### Rationale

ANC-009 and ANC-010 establish the shared backend trait. The Phase E brief defines its methods, async default and sync feature. Publication and use by beads-cache and btit are recorded by ADR-BDC-1106.

### Success Criteria

**Acceptance Criteria:**

- [ ] Inspect sc-beads and confirm the backend trait defines context, list_page, get_many, dependencies and apply.
- [ ] Inspect the default trait and confirm its methods are async using tokio.
- [ ] Compare builds with the sync feature disabled and enabled: the blocking trait variant exists only in the enabled build, following sc-storage’s feature pattern.