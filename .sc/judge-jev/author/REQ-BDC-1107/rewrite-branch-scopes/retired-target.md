# Requirement: bdc holds only cache and daemon commands

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1107: bdc holds only cache and daemon commands

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- `bdc` MUST expose only the `bdc cache` and `bdc daemon` command groups.
- bd verbs, including `bd create`, MUST run through the stock bd CLI connected to the daemon.

### Rationale

ANC-008 assigns bd verbs, including `bd create`, to stock bd connected to the daemon. It reserves `bdc` for the cache and daemon command groups.

### Success Criteria

**Acceptance Criteria:**

- [ ] Enumerating `bdc` command groups finds only `bdc cache` and `bdc daemon`.
- [ ] Invoking `bd create` through stock bd connected to the daemon exercises the connected bd operation.
