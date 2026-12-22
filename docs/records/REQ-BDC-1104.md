# Requirement: Daemon serves bd's /v0 API

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1104: Daemon serves bd's /v0 API

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- The daemon MUST serve `/v0` according to bd v1.4.2's `internal/httpapi/spec/openapi.v0.yaml`, including handshake `api_version` value `v0`, `wire_revision` value `2`, and `problem+json` error bodies.
- Stock bd v1.4.2 `bd connect` MUST accept the daemon.

### Rationale

ANC-005 requires the daemon to expose bd's own HTTP API so the stock bd client accepts it. The pinned OpenAPI document supplies the protocol contract, including its handshake values and error bodies.

### Success Criteria

**Acceptance Criteria:**

- [ ] Conformance checks against bd v1.4.2's OpenAPI document verify the daemon's `/v0` responses, handshake `api_version` value `v0`, `wire_revision` value `2`, and `problem+json` error bodies.
- [ ] Stock bd v1.4.2 `bd connect` accepts the daemon as its server.
