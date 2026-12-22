# Requirement: Per-database SQLite file: open on use, close when idle, reopen on request

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1120: Per-database SQLite file: open on use, close when idle, reopen on request

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- Each Dolt database MUST have its own SQLite file in the data directory.
- A Dolt database’s SQLite file MUST be opened on the first request for that database.
- A Dolt database’s SQLite file MUST be closed after 1 hour with no request for that database.
- A request for a Dolt database whose SQLite file was closed MUST reopen that file and be answered from it.

### Rationale

Decision D-4 sets the SQLite file lifecycle per Dolt database: a separate file, opened on demand, closed after one hour without requests, and reopened to answer the next request. The owner decided this lifecycle on 2026-12-22.

### Success Criteria

**Acceptance Criteria:**

- [ ] Inspect the data directory and confirm each Dolt database has a separate SQLite file.
- [ ] Drive the first request for a database and observe that its SQLite file opens.
- [ ] Advance a controlled clock to 1 hour after the database’s last request and observe the file close.
- [ ] Issue a request after the database’s file has closed and observe that the file reopens and supplies the answer.