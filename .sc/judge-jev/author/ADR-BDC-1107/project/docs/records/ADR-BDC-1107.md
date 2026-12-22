# Decision: Consumer-neutral product with a generic notify hook

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  
**Decision Date:** 2026-12-22  

---

## ADR-BDC-1107: Consumer-neutral product with a generic notify hook

**Status:** Approved  

### Context

A recorded conflict needs a person or agent to resolve it, so someone must be notified. The current deployment uses an agent-messaging system, while other consumers and plain bd users do not; the product must remain usable by all of them.

### Decision

Product code names no consumer. The conflict hook runs a generic configured notify command, and consumer-specific agent messaging lives in agent tooling.

### Rationale

This carries ADR-BDC-0010 forward: consumer-specific messaging belongs outside product code, and the boundary lint enforces that separation mechanically. Sources: ANC-015 and D-6 (recommended) in the Phase E plan and locked anchors.

### Consequences

**Positive:**

- The product stays usable by any consumer.
- Consumer-specific messaging changes do not touch product code.
- The boundary lint enforces consumer neutrality mechanically.

**Negative:**

- A consumer that wants agent messaging must configure a notify command or hook script itself.
- The product cannot offer a built-in agent notification.

### Alternatives Considered

#### Alternative 1: Built-in agent-messaging call

**Description:**

Call the current deployment's agent-messaging system from the product.

**Cons:**

- Couples the product to one consumer and breaks ADR-BDC-0010.

**Why Rejected:**

It couples the product to one consumer and breaks ADR-BDC-0010.

#### Alternative 2: Compiled plugin interface per messaging system

**Description:**

Compile a plugin interface into the daemon for each messaging system.

**Cons:**

- Every new consumer would need a product change and release.

**Why Rejected:**

Every new consumer would need a product change and release.

#### Alternative 3: No notification; users poll the conflicts list

**Description:**

Provide no notification and leave users to poll `bdc cache conflicts list`.

**Cons:**

- Conflicts would go unnoticed and accumulate because nothing is discarded.

**Why Rejected:**

Conflicts would go unnoticed and, because nothing is discarded, pile up.

#### Alternative 4: Reuse bd hooks

**Description:**

Use bd's own hooks for cache conflict notifications.

**Cons:**

- bd no longer runs hooks for this and never sees the cache's local conflicts.

**Why Rejected:**

bd no longer runs hooks for this, and bd never sees the cache's local conflicts.