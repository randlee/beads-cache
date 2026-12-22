# Requirement: Workspace generated from the sc-runtime v0.7.1 template

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1101: Workspace generated from the sc-runtime v0.7.1 template

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- The beads-cache workspace MUST be generated from the sc-runtime v0.7.1 template with `just new` and variables `db=sqlite`, `mcp=true`, `cron=true` and `ui=none`.
- The workspace's daemon, config, logging, transport and storage MUST come from sc-runtime crates rather than beads-cache code.

### Rationale

ANC-001 and ANC-020 establish the workspace origin and the ownership of runtime services. The owner selected a clean sc-runtime v0.7.1 install; generation uses the specified template variables, while sc-runtime supplies the daemon, config, logging, transport and storage.

### Success Criteria

**Acceptance Criteria:**

- [ ] Generation evidence identifies the sc-runtime v0.7.1 template, `just new`, and variables `db=sqlite`, `mcp=true`, `cron=true`, `ui=none`.
- [ ] Inspection of the generated workspace finds daemon, config, logging, transport and storage provided by sc-runtime crates rather than beads-cache implementations.