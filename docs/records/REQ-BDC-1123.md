# Requirement: Offline claims stand locally; a later refusal is not a conflict

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1123: Offline claims stand locally; a later refusal is not a conflict

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- An admitted /v0 claim made while bd is unreachable MUST be answered as successful from the local store.
- When bd later refuses an admitted /v0 claim made while bd was unreachable, the cache MUST set the claim’s outbox entry to state `resolved`.
- When bd refuses an admitted /v0 claim made while bd was unreachable, the cache MUST replace the local issue row with bd’s current row.

### Rationale

ANC-012 and owner decision D-1 establish that an admitted offline claim stands locally. The owner’s words are “if claim succeeds offline, we move on.” A later refusal resolves the claim’s entry and replaces the local row with bd’s current row. REQ-BDC-1112 defines why a refused claim is not a conflict. The resolved state releases later entries under REQ-BDC-1109; an entry based on the refused claim can then meet bd’s newer revision and become a conflict under REQ-BDC-1112.

### Success Criteria

**Acceptance Criteria:**

- [ ] With bd unreachable, an admitted /v0 claim returns success from the local store.
- [ ] After bd refuses that claim, its outbox entry has state resolved.
- [ ] When bd refuses that claim, the local issue row equals bd’s current row.