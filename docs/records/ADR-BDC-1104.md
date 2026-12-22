# Decision: Dolt-shaped conflicts

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  
**Decision Date:** 2026-12-22  

---

## ADR-BDC-1104: Dolt-shaped conflicts

**Status:** Approved  

### Context

bd is backed by Dolt. A local write and a bd change can collide; edits on both sides are rare, but neither version may be discarded.

### Decision

Store each conflict as base, ours and theirs rows, as Dolt does, and keep both versions until resolution.

### Rationale

ANC-014 supplies the conflict model. Last-writer-wins is rejected because it loses data. Refuse-on-conflict is rejected because it blocks offline work.

### Consequences

**Positive:**

- Neither version is discarded.
- The shape matches Dolt, which backs bd, so resolution is familiar.
- A hook can notify whoever must resolve the conflict.

**Negative:**

- Unresolved conflicts accumulate until a person or agent resolves them.
- The local version is served while a conflict is open, so the cache and bd disagree for that issue.
- Storing base, ours and theirs triples the rows for conflicted issues.
