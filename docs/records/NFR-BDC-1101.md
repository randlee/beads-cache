# Requirement: Answers do not wait on bd

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-23  
**Owner:** arch-bdc  

---

## NFR-BDC-1101: Answers do not wait on bd

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- Requests to cached /v0 read operations MUST be answered from the local store without waiting on bd, including when bd is unreachable.
- Requests to cached /v0 write operations MUST be answered from the local store without waiting on bd, including when bd is unreachable.

### Rationale

Cached operations remain available from the local store independently of bd connectivity. Forwarded operations are outside this responsiveness requirement.

### Success Criteria

**Acceptance Criteria:**

- [ ] With a controlled bd adapter withholding responses, each cached read operation returns the local-store answer before that adapter is released.
- [ ] With a controlled bd adapter withholding responses, each cached write operation returns the local-store answer before that adapter is released.
- [ ] With bd configured as unreachable, requests to cached read and cached write operations return local-store answers.
