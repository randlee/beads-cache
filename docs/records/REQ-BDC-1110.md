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
- If bd already holds the id when the create is delivered, the create MUST be recorded as a conflict.

**MUST NOT statements:**

- A locally minted id MUST NOT change after delivery to bd.

### Rationale

Phase E plan §3.4 and decision D-2 require locally minted bd-compatible identifiers to remain final after delivery. Recording an existing-id create as a conflict preserves the collision outcome rather than changing that identifier; this is consistent with the conflict-preservation concern of ANC-014.

### Success Criteria

**Acceptance Criteria:**

- [ ] An issue created locally has an id minted from the specified bd algorithm and the database prefix.
- [ ] Delivering a local create to bd leaves its locally minted id unchanged.
- [ ] Delivering a create whose id bd already holds records that create as a conflict.
