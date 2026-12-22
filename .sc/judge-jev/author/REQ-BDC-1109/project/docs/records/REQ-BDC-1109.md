# Requirement: Outbox delivery order and retry

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1109: Outbox delivery order and retry

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- The pusher MUST deliver a pending outbox entry only after each earlier entry for the same issue and each entry it has an after-edge to is either confirmed by bd or in state `resolved`.
- The pusher MUST send an outbox entry again on the next push if its delivery failed because bd was unavailable.

**MUST NOT statements:**

- The pusher MUST NOT send an outbox entry again after bd refuses it or its precondition fails.

### Rationale

ANC-012 and ANC-014, together with plan §3.3, define delivery of locally committed writes. Earlier same-issue entries and after-edge targets stop blocking delivery when bd confirms them or their state is `resolved`. Unavailable delivery is retried on the next push, while refusal or a failed precondition prevents sending that entry again. Keeping the entry and its conflict rows belongs to REQ-BDC-1112, as assigned by the fresh source brief.

### Success Criteria

**Acceptance Criteria:**

- [ ] A push does not deliver an entry while an earlier same-issue entry or an after-edge target is neither bd-confirmed nor in state `resolved`.
- [ ] A pending entry can be delivered after every earlier same-issue entry and every after-edge target is bd-confirmed or in state `resolved`, including a mixture of those outcomes.
- [ ] After an unavailable delivery result, the next push sends the entry again.
- [ ] After bd refuses an entry, subsequent pushes do not send that entry again.
- [ ] After an entry fails its precondition, subsequent pushes do not send that entry again.
