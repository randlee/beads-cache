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
- While the mount's transport is sc-bd-http and bd is reachable, GET /v0/beads/context MUST advertise every forwarded capability token in bd's context response.

**MUST NOT statements:**

- GET /v0/beads/context MUST NOT advertise any unimplemented cached behaviour token, even when bd reports it.


### Rationale

The cached token set lets bd clients discover the operations and argument behaviours the daemon implements. It includes search, combined update-and-claim, and title, id and no-assignee list filters. A client refuses search before dialing when issues.list.search is absent. The pinned bd query builder lowercases q; for id-shaped text it matches the exact id, an id prefix, a title substring or an external-reference substring, and otherwise matches a title substring or an id substring. This explains the search advertisement without adding query execution to this record's concern.

Only a reachable HTTP upstream enables uncached forwarding. Its advertised tokens do not authorize advertising an unimplemented behaviour of a cached operation; those tokens remain excluded even when bd reports them. The served context route has no capability token. REQ-BDC-1126 governs forwarding.


### Success Criteria

**Acceptance Criteria:**

- [ ] With bd unreachable, the returned capability list contains all 28 cached capability tokens, including issues.list.search, issues.update.claim, issues.list.title, issues.list.ids and issues.list.noAssignee.
- [ ] For each behaviour of a cached operation the daemon does not implement, its token is absent from the returned list; this also holds for a cached-operation behaviour token reported by bd while the mount uses sc-bd-http and bd is reachable.
- [ ] With sc-bd-http selected and bd reachable, the returned list includes each bd-reported token for an operation forwarded under REQ-BDC-1126, together with the cached baseline.
- [ ] The returned list contains no invented token for the context route.
