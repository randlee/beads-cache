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

- While bd is reachable, the daemon MUST answer each offered uncached /v0 request with bd's response obtained by forwarding that request unchanged to bd.
- While bd is unreachable, an offered uncached /v0 request MUST receive bd's 503 problem body with code `db_unavailable`.
- A request for an undefined /v0 operation MUST receive bd's 404 problem body whether or not bd is reachable.

### Rationale

Requests outside the cached operation set use bd's behavior while bd is reachable. A defined operation whose upstream is unavailable is distinguished from an operation that bd does not define.

### Success Criteria

**Acceptance Criteria:**

- [ ] For an offered operation the daemon does not cache, supply a controlled bd response while bd is reachable; observe the unchanged forwarded request and the returned bd response.
- [ ] With bd unreachable, request an offered operation the daemon does not cache; the answer is HTTP 503 in bd's problem format with code db_unavailable.
- [ ] Request an operation absent from bd 1.4.2's spec with bd reachable and then unreachable; both answers use bd's HTTP 404 problem body.
