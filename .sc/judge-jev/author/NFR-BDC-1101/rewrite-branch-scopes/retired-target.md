# Requirement: Answers do not wait on bd

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## NFR-BDC-1101: Answers do not wait on bd

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- `/v0` reads MUST be answered from the local store without waiting on bd, including when bd is unreachable.
- `/v0` writes MUST be answered from the local store without waiting on bd, including when bd is unreachable.

### Rationale

ANC-012 makes the local store the source of answers independently of bd connectivity. Reads and writes remain available when bd cannot be reached.

### Success Criteria

**Acceptance Criteria:**

- [ ] With bd responses withheld by a controlled adapter, a `/v0` read returns the local-store answer.
- [ ] With bd responses withheld by a controlled adapter, a `/v0` write returns the local-store answer.
- [ ] With bd configured as unreachable, both read and write requests still return local-store answers.
