# Requirement: MVP HTTP operation boundary

**Status:** Proposed  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** beads-cache maintainers  

---

## REQ-BDC-1103: MVP HTTP operation boundary

**Status:** Proposed  

### Requirement Statement

**MUST statements:**

- The daemon MUST serve the MVP operation set.
- For every bd operation outside the MVP operation set, the daemon MUST return bd's 404 response.

### Rationale

ANC-E06 defines the minimum operation boundary: healthz, context, ready, blocked, issues list/query/get, dependencies list, create, patch, close, reopen, comments, dependencies add, claim, release and heartbeat. Its owner instruction is “Error for mvp” for other bd operations.

### Success Criteria

**Acceptance Criteria:**

- [ ] A request for each operation in the MVP operation set reaches that operation.
- [ ] Requests for bd operations outside the MVP operation set receive bd's 404 response.
