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

btit has the same backend traits inside `src-tauri`, and two backends share one trait. Both btit and beads-cache use tokio. The crate split must let a consumer link only the transport it uses.

### Decision

Use `sc-beads` for the backend trait, with `sc-bd-cli` and `sc-bd-http` as its two transport implementations. Publish all three crates to crates.io for use by beads-cache and btit. The API is async by default and has a `sync` feature.

### Rationale

ANC-009 and ANC-010 provide the sources for this backend crate split. Sharing one backend API avoids keeping separate copies of the same traits in the two consumers.

Rejected alternatives:

- One crate containing both transports: rejected because it forces transport dependencies on consumers.
- A sync-only trait: rejected because both consumers use tokio.

### Consequences

**Positive:**

- btit and beads-cache share one tested backend API.
- A consumer links only the transport it uses.
- Async by default matches both tokio consumers.

**Negative:**

- Three crates must be versioned and published together on crates.io.
- A trait change needs agreement with btit.
- The `sync` feature doubles the trait surface that must be tested.
