# Requirement: Store schema matches bd v1.4.2 (v74)

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1103: Store schema matches bd v1.4.2 (v74)

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- The store-sqlite migrations MUST reproduce the table and column names of bd v1.4.2 schema v74 for `issues`, `dependencies`, `labels`, `comments`, `events`, `config`, `metadata` and `child_counters`.

**MUST NOT statements:**

- The application MUST NOT ship a migration from the BD-CACHE v3 schema.

### Rationale

ANC-004 requires the new store layout to follow the pinned bd schema. The prior cache schema is reference material, not an upgrade path; this record therefore covers schema reproduction and the exclusion of a legacy-schema migration.

### Success Criteria

**Acceptance Criteria:**

- [ ] Comparing the store-sqlite migrations with bd v1.4.2 schema v74 finds the same table and column names for `issues`, `dependencies`, `labels`, `comments`, `events`, `config`, `metadata` and `child_counters`.
- [ ] The shipped migration set contains no migration from the BD-CACHE v3 schema.
