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

bd is too slow for the offline work beads-cache must support. sc-runtime now supplies daemon, storage, cron and MCP, while phase D uses the abandoned sc-runtime 0.5 scaffold. The platform basis must support the offline need without inheriting the old application design.

### Decision

Regenerate beads-cache from the sc-runtime v0.7.0 template. Treat the current crates only as references for working module implementations and tests. Abandon phase D on integrate/phase-d.

### Rationale

A fresh scaffold puts runtime services in sc-runtime and leaves beads-cache with its own domain code. The current crates supply reference implementations and tests rather than an inherited application design. Sources: ANC-001, ANC-002 and ANC-020; owner Q23 defers the domain-code size estimate until the design is final.

### Consequences

**Positive:**

- sc-runtime owns daemon, config, logging, storage, cron and MCP code, so beads-cache keeps only its own domain code. Its size is estimated when the design is final, as owner Q23 requires.
- The application inherits no design from the old crates.

**Negative:**

- Rebuilding the application from scratch means working features must be re-earned and re-tested.
- The phase D work on integrate/phase-d is discarded.
- beads-cache must track sc-runtime releases.

### Alternatives Considered

#### Alternative 1: Upgrade the current application in place

**Description:**

Keep the current application and upgrade its runtime foundation.

**Cons:**

- Architectural inertia in the existing 67k-line application.

**Why Rejected:**

Upgrading in place carries the architectural inertia of the current application rather than starting from the sc-runtime 0.7 scaffold.

#### Alternative 2: Merge phase D first

**Description:**

Merge the integrate/phase-d work before regenerating the application.

**Cons:**

- Phase D uses the abandoned sc-runtime 0.5 scaffold.

**Why Rejected:**

Phase D is abandoned; its 0.5 scaffold is not the chosen platform basis.