# Requirement: Locally minted bd-compatible ids

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1110: Locally minted bd-compatible ids

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- Each issue created locally MUST receive an id minted with bd's algorithm.
- If bd refuses a create because it already holds that id, the cache MUST record the create as a conflict.

**MUST NOT statements:**

- A locally minted id MUST NOT change after bd has accepted its create.

### Rationale

Locally created issues use bd's identifier algorithm. Acceptance of the create fixes the identifier; an identifier already held by bd is handled as a conflict.

### Success Criteria

**Acceptance Criteria:**

- [ ] A locally created issue receives an identifier produced by bd's algorithm.
- [ ] An identifier remains unchanged after bd accepts its create.
- [ ] A create refused because bd already holds its identifier is recorded as a conflict.
