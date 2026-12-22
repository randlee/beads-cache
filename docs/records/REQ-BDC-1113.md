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

- When a conflict hook job is configured, recording a conflict MUST run that job once with the conflict’s database, issue id, base, ours and theirs rows.
- When no conflict hook job is configured, recording a conflict MUST run no conflict hook job.

**MUST NOT statements:**

- A conflict hook job that fails or times out MUST NOT stop outbox delivery.

### Rationale

ANC-015 and decision D-6 establish the conflict hook as a configured reaction to a recorded conflict. The hook’s absence or failure does not stop delivery. Keeping conflicts belongs to REQ-BDC-1112; consumer actions belong to ADR-BDC-1107.

### Success Criteria

**Acceptance Criteria:**

- [ ] Record a conflict with a configured job and verify exactly one invocation containing its database, issue id, base, ours and theirs rows.
- [ ] Record a conflict without a configured job and verify that no conflict hook job runs.
- [ ] Drive a configured hook job to failure and to timeout using controlled inputs and verify that outbox delivery continues.