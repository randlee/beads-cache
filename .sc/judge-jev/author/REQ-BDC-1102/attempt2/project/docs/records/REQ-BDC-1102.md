# Requirement: bd 1.4.2 is the pinned bd version

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1102: bd 1.4.2 is the pinned bd version

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- The store schema MUST be taken from bd v1.4.2.
- The /v0 wire types MUST be generated from bd v1.4.2's `openapi.v0.yaml`.
- The conformance fixtures MUST be bd v1.4.2's recorded `--json` output.

### Rationale

ANC-003 pins the store schema, /v0 wire types and conformance fixtures to the same bd release. The corrected source brief assigns each artifact its own provenance obligation.

### Success Criteria

**Acceptance Criteria:**

- [ ] Compare the store schema provenance with bd v1.4.2.
- [ ] Compare the /v0 wire-type generation source with bd v1.4.2's openapi.v0.yaml.
- [ ] Compare the conformance fixtures with bd v1.4.2's recorded --json output.
