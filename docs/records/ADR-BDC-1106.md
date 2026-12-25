# Decision: Three published backend crates shared with btit

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  
**Decision Date:** 2026-12-22  

---

## ADR-BDC-1106: Three published backend crates shared with btit

**Status:** Approved  

### Context

btit and beads-cache both need to read and write bd. Today each would carry its own copy of the backend code: btit's traits live inside its src-tauri app, and sc-beads is an unpublished verbatim copy. Fixes therefore drift between the copies.

A consumer using the CLI transport must not be forced to compile an HTTP client, and an HTTP consumer must not be forced to compile the CLI transport. Both consumers use tokio, while the two transports need to share one backend trait.


### Decision

Use sc-beads for the backend trait, sc-bd-cli for the CLI implementation and sc-bd-http for the HTTP implementation. Publish all three crates to crates.io for use by both beads-cache and btit. Make the backend trait async by default, with a sync feature.


### Rationale

A shared backend trait gives btit and beads-cache one tested backend API, while separate transport crates let a consumer link only the transport it uses. The async default matches both tokio consumers.

Rejected alternative: one crate with both transports. It was rejected because it forces transport dependencies on consumers that do not use them.

Rejected alternative: sync-only trait. It was rejected because both consumers use tokio.

Sources: ANC-009 and ANC-010, and the clarified backend-crate brief in the Phase E plan.


### Consequences

Positive consequences:

- btit and beads-cache share one tested backend API.
- A consumer links only the transport it uses.
- The async default matches both tokio consumers.

Negative consequences:

- Three crates must be versioned and published together on crates.io.
- A backend trait change needs agreement with btit.
- The sync feature doubles the trait surface that must be tested.
