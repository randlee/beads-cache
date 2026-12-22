# Decision: CLI transport first, HTTP only for remote

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  
**Decision Date:** 2026-12-22  

---

## ADR-BDC-1105: CLI transport first, HTTP only for remote

**Status:** Approved  

### Context

The cache needs a transport to bd that works today without managing a local bd server process. The bd CLI works today; bd connect HTTP mode is experimental in 1.4.0.

### Decision

Use sc-bd-cli as the default transport to bd. Use sc-bd-http only for a configured remote bd server. The daemon never supervises bd serve.

### Rationale

Source: ANC-011 and the corrected Phase E record brief.

Rejected alternatives:

- Supervising a local bd serve: it requires process management outside the invocation scope.
- HTTP only: the CLI transport works today, while bd connect HTTP mode is experimental in 1.4.0.

### Consequences

**Positive:**

- The bd CLI transport works today, with no server to start.
- HTTP is used only where a remote server already exists.
- The daemon manages no child server process.

**Negative:**

- Each bd CLI call spawns a process and is slow; the cache hides this cost from callers, but the pusher still pays it.
- The two transports must pass one contract suite.
- A local bd serve, if present, is not used.
