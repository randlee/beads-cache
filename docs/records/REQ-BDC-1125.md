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
- For each command in the bd-compatible command set with arguments the target supports, `bdc` MUST send bd 1.4.2's `/v0` HTTP messages to the configured base URL using the selected Dolt branch.
- For an argument requiring a capability token absent from the target context, `bdc` MUST refuse the command with bd 1.4.2's client message before sending the command's operation request.
- For each command in the bd-compatible command set, `bdc`'s `--json` output MUST equal bd 1.4.2's `--json` output for the same state.

### Rationale

The owner requires the bdc client to be interchangeable with bd against the daemon or a bd serve host. The target's context controls which capability-dependent arguments it supports. GET /v0/beads/context capability discovery is permitted before refusal; an unsupported command's operation request is not. The same command interface, HTTP messages and JSON results preserve bd compatibility on the repository-selected branch.

### Success Criteria

**Acceptance Criteria:**

- [ ] Enumerate the bd-compatible command set and compare its arguments with bd 1.4.2, including create --file and ready/update --claim.
- [ ] For each listed command with arguments supported by the target, compare outbound HTTP messages with bd 1.4.2 using the same inputs against a configured daemon URL and bd serve host URL, with the branch selected in .beads/.
- [ ] Supply target contexts with a required argument capability absent and observe bd's refusal message without that command's operation request. Permit GET /v0/beads/context discovery before refusal. Repeat with the token present to distinguish target-supported arguments.
- [ ] For each listed command, compare bdc --json output with bd 1.4.2 --json output for the same state.
