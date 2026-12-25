# Requirement: MCP tools generated from typed admin ops

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1119: MCP tools generated from typed admin ops

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- Every MCP tool exposed by the daemon MUST be generated from the typed admin operation list registered with sc-runtime.

### Rationale

Source: Phase E plan task E3.4. The supplied clause makes the typed admin operation list registered with sc-runtime the source of every MCP tool; no MCP tool is written by hand.

### Success Criteria

**Acceptance Criteria:**

- [ ] Inspect each MCP tool exposed by the daemon and verify its generation source is the typed admin operation list registered with sc-runtime.
- [ ] Inspect the MCP tool implementation set and find no tool written by hand.
