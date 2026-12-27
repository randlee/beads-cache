# Phase E intent

Read this before any phase E work. It is to this phase what `CLAUDE.md` is to the repository: why the phase exists, what it builds, and how to decide when the plan is silent. The owner's words, and the testable statements made from them, live in [anchors.json](anchors.json). The plan is judged against those statements. Waves, seams and code are in [plan.md](plan.md). The repository's layers and consumers are in `.sc/hexide/context.md`.

Epic `bdc-phase-e`. Architect arch-bdc. Phase lead bc-lead. Integration branch `integrate/phase-e`, cut from develop. Mode: hexide-bd lite.

## Why this phase exists

Agents work against bd issue stores on a remote Dolt server. Two things hurt:

- **bd is too slow to call on every read and write.**
- **Work stops when the network does:** the VPN drops, the Wi-Fi is flaky.

beads-cache exists to fix both. It keeps the part of a bd store that agents actually work on on the local machine. It answers from that copy at once, keeps accepting writes while offline, and reconciles with bd in the background.

Phases A to D built that cache in a shape that no longer fits: a home-grown runtime, a private CLI dialect and a schema of its own. Phase E rebuilds it on sc-runtime and makes it speak bd's own language.

## The current code is reference only

The code in `crates/` today, and on `integrate/phase-d`, is **reference only**. Use it as a source of working implementations and tests for specific modules: bd argv building, error classification, deadline handling, scope filtering, ready rules. Phase E is **not** a refactoring of it.

**No architectural inertia from the current crates may shape what we build.** Design phase E from the anchors, bd's design and sc-runtime's design, as if the current code did not exist. Only then look in the old code for a working piece to port into a module whose shape is already decided. "That is how it is today" never justifies a crate boundary, trait, layout, data flow or name; that also covers keeping one. If the new design happens to match the old, it must be because the anchors, bd or sc-runtime call for it. (ANC-020)

## What we are building

**A fast, offline-capable local bd server:**

- **sc-runtime application:** beads-cache becomes a standard sc-runtime 0.7 tokio application, generated from the template. Runtime concerns (daemon, config, logging, transport, storage engine, scheduling) belong to sc-runtime, not to us.
- **One daemon per computer.** It serves every Dolt database of one bd/Dolt server, each under its own mount (`/db/<name>`). Usually 5–10 of 30–50 databases are active in any hour.
- **bd's own protocol.** The daemon speaks bd's `/v0` HTTP API. Agents keep using the stock `bd` CLI pointed at the daemon with `bd connect`. There is no new CLI dialect to learn. `bdc` keeps only cache administration.
- **Local source of truth.** Writes commit locally and return. An outbox delivers them to bd later, in order, and survives restarts and outages.
- **Partial copy.** The cache holds only configured filtered scopes plus the beads that block them, never a whole store.
- **Conflicts are kept, never lost.** When a local change and a bd change collide, both versions are kept the way Dolt keeps them (base, ours, theirs). A hook notifies an agent to resolve it.
- **Shared backend crates.** `sc-beads` (the backend trait), `sc-bd-cli` and `sc-bd-http` (its two implementations) are published to crates.io and used by both beads-cache and btit.

## How to decide when the plan is silent

- **Prefer what bd does.** If bd 1.4.2 has a behaviour, a field, an error code or a design for it, copy that. Fidelity to bd is the product, not excess.
- **Prefer what sc-runtime provides.** If sc-runtime has it, use it. If it falls short, ask the sc-runtime architect for it upstream; don't build a local substitute. A temporary local copy needs an open upstream bead.
- **Local first, bd later.** No user-facing path waits on bd. Background paths may be slow.
- **Never discard data.** A refused or conflicting write is kept and reported, never dropped or overwritten silently.
- **Compute, don't store, what bd computes.** Ready and blocked are derived at read time.
- **No code without a need.** Every module traces to an anchor or a record. Deleting old code is progress: the phase is expected to end much smaller than it starts.
- **The product stays consumer-neutral.** Notification is a generic hook. Agent-messaging specifics live in the agent tooling (`.sc/`), not in the product.
- **Tests are deterministic.** Drive logic with controlled inputs (fake backend, manual clock). Never use sleeps, real time or load.

## What this phase is not

- **Not an upgrade of the current code.** The scaffold is regenerated. Existing crates are reference until ported or deleted. `integrate/phase-d` is reference only.
- **No migration of the current cache schema.** The store matches bd's schema.
- **Not BDP.** BDP is deferred.
- **Not a whole-store mirror, not a `bd serve` supervisor,** and no bd hook compatibility.

## How the phase runs

1. **The plan comes first:** `plan.md`, hardened.
2. **Then the records.** All old REQ, NFR and ADR records are removed and rewritten by req-author on the new judge-jev, Raptor-compliant, with ids from 1101. Records are never edited into shape.
3. **Then four waves:**
   - (1) scaffold and contracts;
   - (2) read path;
   - (3) write path;
   - (4) remote transport, clients and cutover.
4. **Size:** about 67k source lines today. A firm target is set when the wave design is final.

## Open as of 2026-12-22

- **btit architect:** the shared crate API is agreed with them before any bead touching `sc-beads`, `sc-bd-cli` or `sc-bd-http` is cut.
- **Decision beads:** `bdc-phase-e.1` (idle-close period), `bdc-phase-e.2` (keep the consumer-neutral rule, ADR-BDC-0010), `bdc-phase-e.3` (btit architect), `bdc-phase-e.16` (D-7: local writes outside every scope).
