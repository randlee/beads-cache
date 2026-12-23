# Requirement: Cache holds scope members plus their blockers

**Status:** Approved  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** arch-bdc  

---

## REQ-BDC-1111: Cache holds scope members plus their blockers

**Status:** Approved  

### Requirement Statement

**MUST statements:**

- A pull MUST store every bead matching a configured scope and every bead in its offline read closure.
- The cache MUST exclude a bead that bd no longer returns or that neither matches a configured scope nor belongs to its offline read closure, unless statement 3 retains it.
- The cache MUST retain a bead with a pending outbox entry until bd confirms its write, or with an open conflict until that conflict is resolved, even outside every configured scope and offline read closure.


### Rationale

Offline ready and blocked answers require the matching beads and their dependency context. Keeping pending work protects local writes and unresolved conflicts until their work is complete.


### Success Criteria

- [ ] A pull stores a matching bead, its transitive blockers, its parent chain and the children needed to evaluate a waits-for gate.
- [ ] A bead outside every configured scope and offline read closure is absent unless retained by statement 3.
- [ ] An id sweep removes a bead bd no longer returns unless it has a pending outbox entry or an open conflict.
- [ ] An out-of-scope bead with a pending outbox entry stays stored until confirmation; an out-of-scope bead with an open conflict stays stored until resolution.
