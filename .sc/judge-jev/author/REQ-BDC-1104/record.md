# Requirement: bdc administrative command surface

**Status:** Proposed  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** beads-cache maintainers  

---

## REQ-BDC-1104: bdc administrative command surface

**Status:** Proposed  

### Requirement Statement

**MUST statements:**

- `bdc` MUST expose only `bdc cache …` administrative commands and `bdc daemon`.
- bd verbs MUST run through stock `bd` connected to the daemon.

### Rationale

ANC-E07 assigns bead operations to stock `bd` connected to the daemon and keeps cache administration and daemon control in `bdc`. The owner's stated goal is to normalize the CLI with bd; this division preserves bd's command interface without duplicating it in `bdc`.

### Success Criteria

**Acceptance Criteria:**

- [ ] Enumerating `bdc` command paths finds only `bdc cache …` administrative commands and `bdc daemon`.
- [ ] A supported bd verb invoked with stock `bd` connected to the daemon runs against that daemon.
