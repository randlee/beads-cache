# Decision: Conflict hook as a consumer extension point

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  
**Decision Date:** 2026-12-22  

---

## ADR-BDC-1107: Conflict hook as a consumer extension point

**Status:** Approved  

### Context

A recorded conflict needs a person or agent to resolve it, so someone must be told. The team running beads-cache today uses agent messaging, while other consumers use different systems or plain bd. Each consumer wants to react differently, so product notification behavior must remain consumer-neutral.

### Decision

The conflict hook is a consumer extension point, like sc-cron jobs. A consumer configures the hook as an sc-invoke job and names the commands its Monty script may call through a generic run host function, using argv from configuration and never a shell.

The product ships no hook script, and product code names no consumer. The first consumer's hook remains in its agent tooling outside the product: it sends an agent message through monty-invoke and may render that message with sc-compose.

### Rationale

Consumers need different reactions to recorded conflicts without product changes. Keeping hook scripts and messaging in consumer tooling carries ADR-BDC-0010 forward; scripts/lint_no_atm.py enforces the product boundary mechanically. Sources: ANC-015 and the owner's D-6 decision dated 2026-12-22.

### Consequences

**Positive:**

- Any consumer can react to conflicts its own way without a product change.
- The hook uses the same job model operators already configure for cron.
- scripts/lint_no_atm.py mechanically enforces consumer neutrality.

**Negative:**

- A consumer that wants notifications must write and configure a hook script.
- The product offers no notification out of the box.

### Alternatives Considered

#### Alternative 1: Built-in agent-messaging call

**Description:**

Call the current team's agent-messaging system from the product.

**Why Rejected:**

It couples the product to one consumer and breaks ADR-BDC-0010.

#### Alternative 2: Shipped hook with one notify command

**Description:**

Ship a hook script with a single notify command.

**Why Rejected:**

It fixes the hook to one message to one recipient, while consumers want different actions.

#### Alternative 3: Compiled messaging plugins

**Description:**

Compile a plugin interface for each messaging system into the daemon.

**Why Rejected:**

Each new consumer would need a product change and release.

#### Alternative 4: No notification

**Description:**

Leave users to poll bdc cache conflicts list.

**Why Rejected:**

Conflicts would go unnoticed and pile up because nothing is discarded.

#### Alternative 5: Reuse bd hooks

**Description:**

Use bd's own hooks for local cache conflicts.

**Why Rejected:**

bd no longer runs hooks for this, and bd never sees the cache's local conflicts.