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

- `sc-beads` MUST define its default backend trait as async on Tokio with the methods `context`, `list_scope`, `get_many`, `dependencies` and `apply`.
- `sc-beads` MUST provide the blocking variant of the backend trait only behind a Cargo feature named `sync`.


### Rationale

ANC-009 and ANC-010 identify the shared backend trait and its async default. Plan §3.1 names the method set and uses the `sync` feature name consistently with sc-storage. This record concerns the shape of that one shared interface.


### Success Criteria

**Acceptance Criteria:**

- [ ] Inspection of `sc-beads` finds the default backend trait async on Tokio with methods `context`, `list_scope`, `get_many`, `dependencies` and `apply`.
- [ ] Inspection of Cargo feature gates finds the blocking variant provided only behind the feature named `sync`.
