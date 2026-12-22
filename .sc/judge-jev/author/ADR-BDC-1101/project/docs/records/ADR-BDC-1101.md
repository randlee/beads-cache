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

bd is too slow for the offline work the application must support. sc-runtime now supplies daemon, storage, cron and MCP services, while beads-cache has about 67k source lines and an existing phase D scaffold on sc-runtime 0.5.

### Decision

Regenerate beads-cache from the sc-runtime v0.7.0 template. The current crates are reference only for working module implementations and tests; phase D on `integrate/phase-d` is abandoned.

### Rationale

ANC-001, ANC-002 and ANC-020 establish the platform basis: use the sc-runtime scaffold, abandon phase D, and inherit no architecture from the current crates. Runtime services are owned by sc-runtime rather than being maintained as beads-cache runtime code.

### Consequences

**Positive:**

- Runtime code for daemon, config, logging, storage, cron and MCP is owned by sc-runtime; beads-cache shrinks from about 67k to about 38k source lines.
- No design is inherited from the old crates.

**Negative:**

- The app is rebuilt from scratch, so working features must be re-earned and re-tested.
- Phase D work on `integrate/phase-d` is discarded.
- beads-cache now tracks sc-runtime releases.

### Alternatives Considered

#### Alternative 1: Upgrade in place

**Description:**

Upgrade the existing beads-cache application in place.

**Why Rejected:**

Architectural inertia in the existing application of about 67k source lines.

#### Alternative 2: Merge phase D first

**Description:**

Merge the sc-runtime 0.5 scaffold from `integrate/phase-d` before regeneration.

**Why Rejected:**

Phase D is abandoned and its work on `integrate/phase-d` is discarded.
