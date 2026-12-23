# Requirement: Outbox entries after a conflict is resolved

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1122: Outbox entries after a conflict is resolved

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- Resolving a conflict MUST set its outbox entry to state resolved.
- For each pending outbox entry sent for the issue after resolving a conflict, its expected revision MUST equal theirs' revision if it is the first such entry, or the revision bd confirmed for the preceding entry otherwise.


### Rationale

Resolving a conflict releases its outbox entry without resending that entry. Later pending entries start from the recorded bd revision, then follow the revisions bd confirms as those entries are delivered.


### Success Criteria

- Resolving a conflict leaves its outbox entry in state resolved.
- The first later pending entry is sent with theirs' revision as expected; each following entry is sent with the revision bd confirmed for its predecessor.
