# Requirement: Recording a conflict runs the configured conflict hook

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1113: Recording a conflict runs the configured conflict hook

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- When a conflict hook job is configured, recording a conflict MUST run that job once with the conflict’s database, issue id, base, ours and theirs, with base = null for a conflicted create.
- When no conflict hook job is configured, recording a conflict MUST run no conflict hook job.

**MUST NOT statements:**

- A conflict hook job that fails or times out MUST NOT stop outbox delivery.


### Rationale

The configured hook receives the versions needed to resolve the recorded conflict. A conflicted create has no prior row, so its base is null. Hook execution is conditional on configuration and its failure does not prevent delivery.


### Success Criteria

**Acceptance Criteria:**

- [ ] With a configured job and a recorded conflict, a controlled invoker observes one call containing the database, issue id, base, ours and theirs.
- [ ] For a conflicted create, that call carries base = null rather than a fabricated row.
- [ ] With no configured job, recording a conflict produces no job invocation.
- [ ] With a controlled invoker returning failure or timeout, outbox delivery continues.

