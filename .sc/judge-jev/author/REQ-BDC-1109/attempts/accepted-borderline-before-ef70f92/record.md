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

- The pusher MUST deliver a pending outbox entry only after every earlier entry for the same issue and every entry it has an after-edge to is confirmed by bd.
- An outbox entry whose delivery failed because bd was unavailable MUST stay pending and be sent again on the next push.
- An outbox entry refused by bd or failing its precondition MUST remain an outbox entry with state `refused` or `conflict` without ever being sent again.

### Rationale

ANC-012 and ANC-014, together with plan §3.3, define delivery of locally committed writes and retention of delivery outcomes. The corrected brief names three separate obligations: ordered delivery after prerequisites, retry after unavailability, and retention without retry after refusal or a failed precondition.

### Success Criteria

**Acceptance Criteria:**

- [ ] With an earlier entry for the same issue unconfirmed, a push does not deliver the later entry.
- [ ] With an after-edge target unconfirmed, a push does not deliver its dependent entry; after both prerequisite sets are confirmed, the entry can be delivered.
- [ ] After an unavailable result, the entry remains pending and the next push sends it again.
- [ ] After a refusal or precondition failure, the retained entry has state `refused` or `conflict`, and subsequent pushes do not send it again.
