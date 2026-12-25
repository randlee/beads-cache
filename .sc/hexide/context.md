# beads-cache: Hexide context

Status: phase-E target architecture (2026-12-22). Intent: `docs/plans/phase-e/intent.md`; anchors: `docs/plans/phase-e/anchors.json` (ANC-001..020, locked); records: REQ/NFR/ADR-BDC-1101.. (PR #145). Epic: `bdc-49h`.

## What this repository is

A local, offline-capable source of truth for filtered subsets of bd (beads) issue stores. It exists so agents keep working when the VPN drops or Wi-Fi is flaky, and because bd is too slow to call on every read. One daemon per computer serves every Dolt database on one bd/Dolt server. Each database gets its own mount root (`/db/<name>`), which speaks bd's own `/v0` HTTP API (bd 1.4.2). Stock `bd connect` is the primary client. Writes commit locally and reach bd later, through a durable outbox.

## Layers (onion, innermost first)

1. **Contract crates (shared, published to crates.io, co-owned with btit)**
   - `sc-beads`: the btit backend traits, the async backend trait, and the `/v0` wire types generated from bd's `openapi.v0.yaml`. No I/O.
   - `sc-bd-cli`: implements the backend trait by running the bd CLI. This is the MVP transport.
   - `sc-bd-http`: implements the same trait as a client of a remote `bd serve`. It is used only when a remote server is configured.
2. **Domain** (generated `service` crate plus domain modules): scopes, sync and refresh, the outbox, Dolt-style conflicts (base/ours/theirs), and local bd-compatible ID allocation. It depends only on `sc-beads` traits and sc-storage traits.
3. **Adapters**
   - `store-sqlite`: sc-storage rows on `sc-runtime-db-sqlite`. The schema matches bd's schema. It has no BD-CACHE v3 compatibility.
   - The `/v0` HTTP surface: bd's routes on the sc-runtime router, following pyr@run's seams. Handlers split `{id}` on its last `:` into an id and a verb. 4xx bodies are always JSON. bd's own spec is served at its own path.
   - Typed sc-runtime operations for `bdc cache …` administration. MCP is generated from the same list, in the last wave.
   - Monty hooks (`monty-invoke`): user scripts, including the conflict hook, which runs a generic configured notify command (ADR-BDC-1107); agent-messaging configuration lives in `.sc/`, outside the product.
4. **Runtime** (sc-runtime 0.7, generated, not owned here): daemon, config, transport, logging and observability, shutdown, instance lock, sc-cron.
5. **Clients**: stock `bd` via `bd connect`, the `bdc` admin CLI, and the Python bindings, which are a thin `/v0` HTTP client.

## Consumers (what exists deliberately for them)

- **btit (beads-task-issue-tracker)** consumes `sc-beads` and the backend crates. Their public API is a cross-repo contract; negotiate it with btit's architect.
- **Agents and scripts running `bd`** consume the `/v0` surface. Field-for-field fidelity with bd 1.4.2 is deliberate, never excess.
- **Python first consumer** consumes the bindings.

## Upstream

- **sc-runtime** (architect `pyr@run`): gaps become upstream requests, not local workarounds (intent.md).
- **bd** (gastownhall/beads): pinned at 1.4.2. Its contract corpus and `bd schema` are the references.

## Deliberately not here

- `bd serve` supervision (ANC-011).
- BDP (ANC-018, deferred).
- bd hooks (not used by bd 1.4.2).
- Whole-store mirroring (ANC-013).
- Migration from BD-CACHE v3 (ANC-004).
