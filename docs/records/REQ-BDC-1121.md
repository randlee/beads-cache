# Requirement: Outbox after-edges to pending local creates

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1121: Outbox after-edges to pending local creates

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- For each `/v0` write, the cache MUST record an after-edge from its outbox entry to the pending outbox create of every locally created issue it references, in the same transaction as the write.
- An outbox entry with an after-edge to an entry in state `refused` or `conflict` MUST stay pending.


### Rationale

ANC-012 and plan §3.3 require cross-issue prerequisites to be recorded atomically with the local write. The referenced local issues are a dependency target, a create's `parent_id` or `dependencies`, or a child id of the form `parent.N`. A refused or conflicted prerequisite leaves the dependent entry pending. REQ-BDC-1109 governs delivery order over the recorded edges.


### Success Criteria

**Acceptance Criteria:**

- [ ] A controlled write referencing pending local creates through each listed reference form records the corresponding after-edges in the write transaction.
- [ ] A controlled transaction failure commits neither the write nor its new after-edges.
- [ ] A dependent entry remains pending when an after-edge target is in state `refused` or `conflict`.
