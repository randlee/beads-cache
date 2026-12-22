# Requirement: Recording a conflict runs the conflict hook

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1113: Recording a conflict runs the conflict hook

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- Recording a conflict MUST invoke the configured Monty conflict hook with the conflict's issue id and its base, ours and theirs rows.

**MUST NOT statements:**

- A conflict hook that fails or times out MUST NOT stop outbox delivery.


### Rationale

ANC-015 and phase E plan §3.5 require the configured conflict hook to receive the recorded conflict's data. A failed or timed-out hook does not stop delivery of queued writes. Conflict retention belongs to REQ-BDC-1112; the script's notify behavior and product messaging-system neutrality belong to ADR-BDC-1107.


### Success Criteria

**Acceptance Criteria:**

- [ ] Recording a conflict with fixed issue id and base, ours and theirs rows invokes the configured hook with those exact values.
- [ ] With controlled hook outcomes representing failure and timeout, neither outcome stops outbox delivery.
