# Requirement: Per-database SQLite file with idle close

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1120: Per-database SQLite file with idle close

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- Each Dolt database MUST have its own SQLite file in the data directory.
- A Dolt database's SQLite file MUST be opened on the first request for that database.
- A Dolt database's SQLite file MUST be closed after 1 hour with no request for that database.

### Rationale

Decision D-4 defines the per-database SQLite file lifecycle. The Phase E record plan uses the recommended one-hour idle-close value; if the owner changes that decision, this record is rewritten.

### Success Criteria

**Acceptance Criteria:**

- [ ] Two distinct Dolt databases have distinct SQLite files in the data directory.
- [ ] Controlled request input for a database's first request opens its SQLite file.
- [ ] Controlled elapsed-time and request inputs show that the database's file closes after 1 hour with no request for that database.
