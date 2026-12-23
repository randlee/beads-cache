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

- `bdc` MUST expose the `bdc cache` and `bdc daemon` command groups and the bd-compatible command set specified by REQ-BDC-1125.
- A stock bd CLI connected to the daemon with `bd connect` MUST execute every command in the bd-compatible command set.


### Rationale

The owner requires bdc's client to be interchangeable with bd against the daemon. The bdc cache and bdc daemon administration groups belong to bdc alone; the stock-bd interoperability duty covers the bd-compatible command set.


### Success Criteria

**Acceptance Criteria:**

- [ ] Inspect the bdc command tree and confirm that bdc cache and bdc daemon are exposed.
- [ ] Confirm that every command in REQ-BDC-1125's bd-compatible command set is exposed by bdc.
- [ ] With stock bd connected to the daemon by bd connect, execute each command in that set using its valid bd 1.4.2 arguments and state and observe its operation's result.
