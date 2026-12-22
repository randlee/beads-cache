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

A built-in agent-messaging call would couple the product to one consumer. The product needs to remain usable by any consumer while the conflict hook can notify through consumer-supplied configuration.

### Decision

Keep the product consumer-neutral: product code names no consumer, the conflict hook runs a generic configured notify command, and consumer-specific agent messaging stays in agent tooling.

### Rationale

This carries ADR-BDC-0010 forward. A built-in agent-messaging call is rejected because it couples the product to one consumer. The boundary lint enforces consumer neutrality mechanically. Sources: ANC-015, ADR-BDC-0010 and D-6 (recommended).

### Consequences

**Positive:**

- The product stays usable by any consumer.
- Consumer-specific messaging changes never touch product code.
- The boundary lint enforces the consumer-neutral boundary mechanically.

**Negative:**

- A consumer that wants agent messaging must configure a notify command or hook script itself.
- The product cannot offer a built-in agent notification.
