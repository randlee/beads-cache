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

- The store-sqlite migrations MUST reproduce the table and column names of bd v1.4.2 schema v74 for issues, dependencies, labels, comments, events, config, metadata and child_counters, except issues.is_blocked.

**MUST NOT statements:**

- The store MUST NOT have an is_blocked column.
- beads-cache MUST NOT ship a migration from the BD-CACHE v3 schema.

### Rationale

ANC-004 and ANC-017 pin the schema names and exclude migration from the previous cache schema. Owner decision D-1 requires ready and blocked to be calculated, never stored; REQ-BDC-1114 owns those calculations.

### Success Criteria

**Acceptance Criteria:**

- [ ] Compare the migrated table and column names with the named bd v1.4.2 schema v74 tables, excluding issues.is_blocked.
- [ ] Inspect the store schema and confirm there is no is_blocked column.
- [ ] Inspect the shipped migrations and confirm there is no migration from the BD-CACHE v3 schema.