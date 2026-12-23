# Requirement: bdc client: bd-compatible commands over bd's HTTP messages

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-23  
**Last Updated:** 2026-12-23  
**Owner:** arch-bdc  

---

## REQ-BDC-1125: bdc client: bd-compatible commands over bd's HTTP messages

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- `bdc` MUST provide the bd-compatible command set with bd 1.4.2's arguments.
- For each command in the bd-compatible command set, `bdc` MUST send bd 1.4.2's `/v0` HTTP messages to the configured base URL using the selected Dolt branch.
- For each command in the bd-compatible command set, `bdc`'s `--json` output MUST equal bd 1.4.2's `--json` output for the same state.

### Rationale

The owner requires the bdc client to be interchangeable with bd against the daemon or a bd serve host. The same command interface, HTTP messages and JSON results let the configured branch be used through either client.

### Success Criteria

**Acceptance Criteria:**

- [ ] Enumerate the bd-compatible command set and compare each command's accepted arguments with bd 1.4.2, including create --file and ready/update --claim.
- [ ] For every listed command, compare captured outbound HTTP messages with bd 1.4.2 using the same inputs, a configured daemon URL and a configured bd serve URL, and the branch selected in .beads/.
- [ ] For every listed command, compare bdc --json output with bd 1.4.2 --json output against the same state.
