# Requirement: Capabilities: cached operations plus bd's while online

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-23  
**Owner:** arch-bdc  

---

## REQ-BDC-1106: Capabilities: cached operations plus bd's while online

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- GET /v0/beads/context MUST advertise all cached capability tokens.
- While bd is reachable, GET /v0/beads/context MUST advertise every capability token reported by bd's context response.


### Rationale

Cached operations remain discoverable independently of bd connectivity. When bd is reachable, clients also learn the capabilities it reports. Forwarding behavior belongs to REQ-BDC-1126.


### Success Criteria

**Acceptance Criteria:**

- [ ] With bd unreachable, the returned context includes every cached capability token.
- [ ] The returned context invents no capability token for the context route itself.
- [ ] With bd reachable and reporting issues.query, the returned context includes issues.query as well as the cached capability tokens.
