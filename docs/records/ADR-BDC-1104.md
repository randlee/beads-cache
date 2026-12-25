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

The cache must preserve two-sided changes when a local write conflicts with bd. bd is backed by Dolt; edits on both sides are rare, but losing either version is unacceptable.

### Decision

Store each conflict as base, ours and theirs, as Dolt does, and keep both versions until resolved. A conflicted create has no base: store its base as absent, never as a fabricated row.

### Rationale

The Dolt conflict model preserves the two versions for resolution instead of discarding data or preventing offline work.

### Consequences

**Positive:**

- Neither version is discarded.
- Matching Dolt's conflict shape makes resolution familiar.
- A hook can notify whoever must resolve a conflict.

**Negative:**

- Unresolved conflicts accumulate until a person or agent resolves them.
- Serving the local version while a conflict is open means the cache and bd disagree for that issue.
- For a conflict with an existing base, storing base, ours and theirs triples the rows; a conflicted create has no base row.

### Alternatives Considered

#### Alternative 1: Last-writer-wins

**Why Rejected:**

It loses data by discarding one version.

#### Alternative 2: Refuse-on-conflict

**Why Rejected:**

It blocks offline work.
