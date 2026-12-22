# Decision: Serve bd /v0 on per-database mounts

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  
**Decision Date:** 2026-12-22  

---

## ADR-BDC-1102: Serve bd /v0 on per-database mounts

**Status:** Approved  

### Context

Stock `bd connect` takes a mount root, while bd serves one project per server. The deployment has 30–50 Dolt databases, with 5–10 active. The daemon needs to serve these databases through bd's HTTP contract so stock clients can connect without changing bd.

### Decision

Serve bd's `/v0` API on one daemon, with a `/db/<name>` mount for each Dolt database.

### Rationale

ANC-005, ANC-006, ANC-016 and ANC-018 establish the protocol and mount layout. The `/v0` API lets stock `bd connect` use the cache, and one daemon avoids a process for each database. bd's OpenAPI document remains the contract; BDP is deferred.

### Consequences

**Positive:**

- Stock `bd connect` works against the cache without a bd change.
- One process serves every database.
- bd's OpenAPI document is the contract.

**Negative:**

- The daemon must follow bd's `/v0` wire changes on every bd upgrade.
- bd's routes remain outside sc-runtime's generated OpenAPI and require their own spec path and the `split_verb` workaround.
- BDP clients remain unsupported until a later phase.

### Alternatives Considered

#### Alternative 1: One daemon per database

**Description:**

Run a separate daemon for each database.

**Why Rejected:**

This increases the process count across 30–50 databases.

#### Alternative 2: Own API

**Description:**

Serve a beads-cache API instead of bd's API.

**Why Rejected:**

Stock `bd connect` could not connect to that API.

#### Alternative 3: BDP now

**Description:**

Serve BDP in this phase.

**Why Rejected:**

BDP exists only on bd main, is experimental, and is deferred.
