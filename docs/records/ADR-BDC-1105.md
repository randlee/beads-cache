# Decision: CLI transport first, HTTP only for remote

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-23  
**Owner:** arch-bdc  
**Decision Date:** 2026-12-22  

---

## ADR-BDC-1105: CLI transport first, HTTP only for remote

**Status:** Approved  

### Context

The MVP needs a transport to bd that works without starting a server. The bd CLI already works, but each invocation starts a process and is slow. Forwarding uncached /v0 operations requires bd's HTTP messages, which sc-bd-http speaks; a remote bd server is not yet available in every deployment. The transport choice must support the MVP and later remote forwarding without making the daemon supervise bd serve.

### Decision

Use sc-bd-cli as the MVP transport to bd. Use sc-bd-http for a configured remote bd server and as the only transport that forwards uncached /v0 operations under REQ-BDC-1126. The daemon never supervises bd serve.

### Rationale

The CLI provides a working MVP without a server to start. Configuring a remote bd server enables sc-bd-http and its /v0 forwarding path. This follows the owner's decision that the bd CLI is for the MVP. Monty is for scripted jobs and hooks, such as the conflict hook and sync rules, rather than calling bd.

### Consequences

**Positive:**

- The MVP needs no bd server.
- When a remote bd server is configured, sc-bd-http supports forwarding and is covered by the same contract suite as sc-bd-cli.

**Negative:**

- Each bd CLI call starts a process and is slow. Callers of cached operations do not wait for this cost, but the pusher pays it; callers of forwarded operations wait on bd.
- Under sc-bd-cli, no operation is forwarded, so uncached operations answer `db_unavailable`.
- Both transports must pass one contract suite.

### Alternatives Considered

#### Alternative 1: Supervise a local bd serve

**Why Rejected:**

It adds process management outside sc-invoke's scope.

#### Alternative 2: HTTP only for the MVP

**Why Rejected:**

A remote bd server is not yet available everywhere the MVP must run.

#### Alternative 3: Call bd through monty-invoke

**Why Rejected:**

The owner declined this: Monty is for scripted jobs and hooks, including the conflict hook and sync rules, rather than calling bd.
