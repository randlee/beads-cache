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

The default transport uses the working bd CLI, while HTTP is reserved for an already configured remote bd server. Monty is reserved for scripted jobs and hooks rather than calling bd. Source: ANC-011 and the owner-approved Phase E transport brief.

### Consequences

**Positive:**

- The bd CLI transport works today, with no server to start.
- HTTP is used only where a remote server already exists.
- The daemon manages no child server process.

**Negative:**

- Each bd CLI call spawns a process and is slow. The cache hides this cost from callers, but the pusher still pays it.
- The two transports must pass one contract suite.
- A local bd serve, if present, is not used.

### Alternatives Considered

#### Alternative 1: Supervising a local bd serve

**Description:**

Start and supervise a local bd HTTP server.

**Why Rejected:**

This requires process management outside the scope of sc-invoke.

#### Alternative 2: HTTP only

**Description:**

Use HTTP as the only transport to bd.

**Why Rejected:**

The bd CLI works today, while bd connect HTTP mode is experimental in 1.4.0.

#### Alternative 3: Calling bd through monty-invoke

**Description:**

Use monty-invoke to call bd.

**Why Rejected:**

The owner declined this: Monty is for scripted jobs and hooks, not for calling bd.