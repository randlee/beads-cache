# Requirement: Python bindings are a thin /v0 client

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1118: Python bindings are a thin /v0 client

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- The Python package MUST act as an HTTP client of the daemon's `/v0` API.

**MUST NOT statements:**

- The Python package MUST NOT contain cache, store or sync logic.


### Rationale

Phase E plan §2 and task E3.2 place the Python package on the daemon's HTTP surface. The brief assigns cache, store and sync implementation outside that package, keeping it a thin client.


### Success Criteria

**Acceptance Criteria:**

- [ ] Inspect the Python package's operation calls and confirm they use HTTP requests to the daemon's `/v0` API.
- [ ] Inspect the Python package and confirm it contains no implementation of caching, storage or synchronization logic.
