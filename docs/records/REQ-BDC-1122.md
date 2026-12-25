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
- For each pending guarded outbox entry sent for the issue after resolving a conflict, its expected revision MUST equal theirs' revision if it is the first such entry, or the revision bd confirmed for the preceding guarded entry otherwise.


### Rationale

Resolution releases the conflicted outbox entry without resending it. Later guarded writes start from the recorded bd revision, then follow the revisions bd confirms for preceding guarded writes. Claim, release, heartbeat, comment and dependency-add entries carry no expected revision and are sent unchanged.


### Success Criteria

- Resolving a conflict leaves its outbox entry in state resolved.
- The first later pending guarded entry is sent with theirs' revision as expected; each following guarded entry is sent with the revision bd confirmed for its guarded predecessor.
- Unguarded entries retain their original payloads.
