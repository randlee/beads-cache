# Requirement: Acknowledged writes survive a crash

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## NFR-BDC-1102: Acknowledged writes survive a crash

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- The daemon MUST retain each acknowledged write across a crash.
- The daemon MUST deliver each acknowledged write to bd after restarting.

### Rationale

ANC-012 and plan §3.3 require an acknowledged write to survive a daemon crash and reach bd after restart. The client acknowledgement precedes neither loss of the write nor abandonment of its later delivery.

### Success Criteria

**Acceptance Criteria:**

- [ ] A controlled crash after a write is acknowledged leaves that write retained when the daemon restarts.
- [ ] After that restart, the acknowledged write is delivered to a controlled bd backend.
