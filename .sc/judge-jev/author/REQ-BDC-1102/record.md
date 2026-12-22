# Requirement: bd HTTP client compatibility

**Status:** Proposed  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** beads-cache maintainers  

---

## REQ-BDC-1102: bd HTTP client compatibility

**Status:** Proposed  

### Requirement Statement

**MUST statements:**

- The daemon MUST serve each implemented `/v0` operation according to bd 1.4.2's `openapi.v0.yaml`.
- An unmodified bd 1.4.2 client using `bd connect` MUST be able to connect to the daemon.

**MUST NOT statements:**

- `GET /v0/beads/context` MUST NOT advertise an operation that the daemon does not implement.

### Rationale

ANC-E05 requires the daemon to serve bd's own HTTP interface so stock clients can use it as a local bd server. Its source asks, "Do we could implement the same http Openapi interface?" The pinned contract and capability advertisement let those clients distinguish the implemented subset. Routing follows the sc-runtime architecture seams identified by ANC-E05.

### Success Criteria

**Acceptance Criteria:**

- [ ] Exercise each implemented `/v0` operation against the bd 1.4.2 `openapi.v0.yaml` contract and verify its requests and responses conform.
- [ ] Connect an unmodified bd 1.4.2 client to the daemon using `bd connect` and verify connection succeeds.
- [ ] Read `GET /v0/beads/context` and verify every advertised operation is implemented by the daemon.
