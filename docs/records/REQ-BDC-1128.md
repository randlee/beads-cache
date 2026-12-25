# Requirement: A refused claim is a conflict the agent is told about

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-23  
**Last Updated:** 2026-12-23  
**Owner:** arch-bdc  

---

## REQ-BDC-1128: A refused claim is a conflict the agent is told about

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- The cache MUST record each claim conflict with base equal to the issue row the local claim was made on, ours equal to the local claimed row, and theirs equal to bd’s current issue row.
- Until a claim conflict is resolved, the local issue row MUST retain the local claim’s assignee and status.
- When a conflict hook job is configured, recording a claim conflict MUST run that job as specified by REQ-BDC-1113.
- For each claim conflict, the cache MUST set the claim’s outbox entry to state `conflict`.

### Rationale

A queued claim refused while bd still holds the issue is a full conflict: its local claim remains visible while its stored versions support resolution. Claim conflicts use the conflict storage of REQ-BDC-1112. Hook execution follows REQ-BDC-1113, including running no hook when none is configured; no notification is promised without a configured hook. REQ-BDC-1109 governs not sending the refused entry again; REQ-BDC-1122 governs resolution. These are separate duties of those records, not additional obligations here. ANC-012 and ANC-014 and the owner’s 2026-12-23 approval supply this concern.

### Success Criteria

- Drive delivery with already_claimed, not_claimable and failed-precondition responses while the issue still exists in bd; each produces a stored claim conflict containing the specified three rows.
- Before explicit resolution, inspect the local row and observe the local claim’s assignee and status.
- With a configured hook, a controlled invoker observes the REQ-BDC-1113 call when the claim conflict is recorded; with no configured hook, it observes no call.
- Inspect the claim’s outbox entry after refusal and observe state `conflict`.
- Drive a 404 response for an absent issue and observe that it is outside the claim-conflict category.
