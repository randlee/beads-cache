# Requirement: sc-bd-cli implements the trait over the bd CLI

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1116: sc-bd-cli implements the trait over the bd CLI

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- `sc-bd-cli` MUST implement the `sc-beads` backend trait by running the `bd` CLI with `--json`.
- When no remote bd server URL is configured, the daemon MUST use `sc-bd-cli` as its transport to `bd`.

### Rationale

ANC-009 assigns the CLI implementation to the shared backend trait. ANC-011 assigns the default transport role to the CLI implementation. The corrected brief states these as two separate obligations; publication and sharing with other consumers are outside this record’s concern.

### Success Criteria

**Acceptance Criteria:**

- [ ] Inspection of the `sc-bd-cli` implementation finds the `sc-beads` backend trait implemented with `bd` CLI invocations containing `--json`.
- [ ] With no remote bd server URL configured, inspecting transport selection finds the daemon selects `sc-bd-cli`.
