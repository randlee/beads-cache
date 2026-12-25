# Requirement: Forwarding uncached /v0 operations to bd

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-23  
**Last Updated:** 2026-12-23  
**Owner:** arch-bdc  

---

## REQ-BDC-1126: Forwarding uncached /v0 operations to bd

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- For a request that has passed the daemon's mount, project and protocol validation, while the mount root's transport is sc-bd-http and bd is reachable, the daemon MUST answer each offered uncached /v0 request with bd's response obtained by forwarding that request unchanged to bd.
- For a request that has passed the daemon's mount, project and protocol validation, while bd is unreachable or the mount root's transport is sc-bd-cli, an offered uncached /v0 request MUST receive bd's 503 problem body with code `db_unavailable`.
- For a request that has passed the daemon's mount, project and protocol validation, a request for an undefined /v0 operation MUST receive bd's 404 problem body whether or not bd is reachable.

### Rationale

Mount, project and protocol validation precedes the proxy response rules, so validation refusals retain their own response. Requests outside the cached operation set use bd's response when their mount uses sc-bd-http and bd is reachable. sc-bd-cli cannot forward requests, so it takes the same unavailable response path as an unreachable bd. A defined operation whose upstream is unavailable is distinguished from an operation that bd does not define.

### Success Criteria

**Acceptance Criteria:**

- [ ] For an offered uncached request that passes mount, project and protocol validation, supply a controlled bd response while the mount root uses sc-bd-http and bd is reachable; observe the unchanged forwarded request and the returned bd response.
- [ ] With bd unreachable or with the mount root using sc-bd-cli even if bd is reachable, an offered uncached request that passes mount, project and protocol validation receives HTTP 503 in bd's problem format with code db_unavailable.
- [ ] An undefined-operation request that passes mount, project and protocol validation receives bd's HTTP 404 problem body with bd reachable and unreachable under both transports. Requests refused by that validation receive the validation refusal instead of these 404 or 503 responses.
