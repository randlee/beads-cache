# Requirement: bdc command surface: cache, daemon and bd-compatible client commands

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-23  
**Owner:** arch-bdc  

---

## REQ-BDC-1107: bdc command surface: cache, daemon and bd-compatible client commands

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- `bdc` MUST expose the `bdc cache` command group.
- `bdc` MUST expose the `bdc daemon` command group.
- `bdc` MUST expose the bd-compatible command set specified by REQ-BDC-1125.
- A stock bd CLI connected to the daemon with `bd connect` MUST execute every command in the bd-compatible command set.


### Rationale

The owner requires the bdc client to be interchangeable with bd against the daemon. Cache and daemon administration remain bdc's own groups; stock-bd interoperability covers the client command set required by REQ-BDC-1125.


### Success Criteria

**Acceptance Criteria:**

- [ ] Inspect the bdc command tree and confirm the bdc cache command group is available.
- [ ] Inspect the bdc command tree and confirm the bdc daemon command group is available.
- [ ] Confirm that every command in REQ-BDC-1125's bd-compatible command set is available through bdc.
- [ ] Connect stock bd to the daemon with bd connect and execute every command in that set with valid bd 1.4.2 arguments and state, observing its operation's result.
