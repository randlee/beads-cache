# Requirement: sc-bd-http implements the trait over a remote bd serve

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1117: sc-bd-http implements the trait over a remote bd serve

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- `sc-bd-http` MUST implement the `sc-beads` backend trait over a remote `bd serve` `/v0` API.
- The daemon MUST use `sc-bd-http` only when a remote bd server URL is configured.

**MUST NOT statements:**

- The daemon MUST NOT start or supervise a `bd serve` process.

### Rationale

Sources: ANC-009 and ANC-011. The HTTP implementation is one transport for the shared backend trait. Its selection requires a configured remote bd server URL, while process supervision stays outside the daemon. Publication and consumer sharing are context recorded by ADR-BDC-1106.

### Success Criteria

**Acceptance Criteria:**

- [ ] A controlled remote HTTP endpoint exercises the `sc-bd-http` implementation of the `sc-beads` backend trait through the `/v0` API.
- [ ] With no remote bd server URL configured, transport selection does not use `sc-bd-http`.
- [ ] A controlled process-operation recorder observes no daemon attempt to start or supervise `bd serve`.
