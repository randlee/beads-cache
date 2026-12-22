# Decision: Regenerate on the sc-runtime 0.7 scaffold

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  
**Decision Date:** 2026-12-22  

---

## ADR-BDC-1101: Regenerate on the sc-runtime 0.7 scaffold

**Status:** Approved  

### Context

bd is too slow for the offline work beads-cache must support. sc-runtime now supplies daemon, storage, cron and MCP services. Phase E needs a platform basis that uses those services rather than inheriting the old application design.

### Decision

Regenerate beads-cache from the sc-runtime v0.7.1 template. Keep the current crates only as references for working module implementations and tests. Abandon phase D, which uses the sc-runtime 0.5 scaffold on integrate/phase-d.

### Rationale

The sc-runtime platform owns runtime services while beads-cache keeps its domain code. The current crates provide implementation and test references without passing their design to the new application. Sources: ANC-001, ANC-002 and ANC-020; the owner’s Q23 places the size estimate after the design is final.

### Consequences

**Positive:**

- sc-runtime owns daemon, config, logging, storage, cron and MCP code, leaving beads-cache its own domain code; its size is estimated when the design is final.
- No design is inherited from the old crates.

**Negative:**

- The application is rebuilt from scratch, so working features must be re-earned and re-tested.
- Phase D work on integrate/phase-d is discarded.
- beads-cache now tracks sc-runtime releases.

### Alternatives Considered

#### Alternative 1: Upgrade in place

**Description:**

Upgrade the current application rather than regenerate it.

**Cons:**

- Architectural inertia in the existing 67k lines.

**Why Rejected:**

The existing application brings architectural inertia across 67k lines.

#### Alternative 2: Merge phase D first

**Description:**

Merge integrate/phase-d before regenerating.

**Cons:**

- Phase D uses the sc-runtime 0.5 scaffold and is abandoned.

**Why Rejected:**

Phase D uses the sc-runtime 0.5 scaffold and is abandoned.