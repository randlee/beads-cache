# Requirement: Per-database SQLite file: open on use, close when idle, reopen on request

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-23  
**Owner:** arch-bdc  

---

## REQ-BDC-1120: Per-database SQLite file: open on use, close when idle, reopen on request

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- Each mount MUST have its own SQLite file in the data directory.
- A mount's SQLite file MUST be opened on the first request to a cached operation for that mount.
- A mount's SQLite file MUST be closed after 1 hour with no request to a cached operation for that mount.
- A request to a cached operation for a mount whose SQLite file was closed MUST reopen that file.

### Rationale

Only requests to cached operations drive the file lifecycle; forwarded requests under REQ-BDC-1126 do not count as opening, idle-interval or reopening events. Answering a request from the local store is governed by NFR-BDC-1101.

### Success Criteria

**Acceptance Criteria:**

- [ ] For two distinct database-and-branch mounts, observe a distinct SQLite file for each in the data directory.
- [ ] Deliver the first cached-operation request to a mount and observe its file open. A forwarded request does not trigger opening.
- [ ] With controlled time, advance one hour after the latest cached-operation request and observe the file close; forwarded requests do not extend this interval.
- [ ] Deliver a cached-operation request for a mount whose file was closed and observe that same file reopen.
