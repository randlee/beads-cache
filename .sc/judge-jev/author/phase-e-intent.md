# Phase E intent (draft for owner confirmation)

Status: intake complete pending owner confirmation, 2026-12-22. Architect: arch-bdc (hexide-bd-architect, lite).

## Intent

beads-cache is regenerated as a full sc-runtime 0.7 tokio application. It is a local, offline-capable source of truth for a filtered subset of bd: one or more filtered scopes, plus the beads that block them. It serves bd's own `/v0` HTTP API, so stock `bd connect` and other bd HTTP clients use it as a fast local bd server. It syncs with bd in the background through a backend crate on crates.io, shared with btit.

## Anchors

Each anchor keeps the owner's words verbatim, where there are any, followed by the testable statement. Q-numbers refer to intake round 4 (2026-12-22).

- **ANC-E01 Full sc-runtime app.** "I am taking moving to full sc-runtime tokio app"; "I would generate scaffolding". The workspace is generated from the sc-runtime 0.7 template. Every local runtime, storage, transport and process-supervision layer is replaced by sc-runtime. (Q1, Q2)
- **ANC-E02 Phase D is reference only.** "Abandon phase-d". Phase D (`integrate/phase-d`, sc-runtime 0.5) does not land. Epic `bdc-vqt` is closed as superseded. It is a reference for how the daemon is assembled. (Q3)
- **ANC-E03 bd 1.4.2.** "Upgrade to 1.4.2 (released today)". bd 1.4.2 is the pinned version. Its `bd schema` and contract corpus are the references. (Q4)
- **ANC-E04 Match bd schema.** "Don't worry about current schema (migration). Current schema is reference only. I would match bd schema." The store matches the bd schema. There is no migration from BD-CACHE v3. (Q20)
- **ANC-E05 Serve bd's HTTP API.** "Do we could implement the same http Openapi interface?" The daemon serves bd's `/v0` API, pinned to bd 1.4.2's `openapi.v0.yaml`. It advertises only the operations it implements, via `GET /v0/beads/context`. Stock `bd connect` is a supported client. Routing follows the sc-runtime architect's seams (2026-12-22). (Q5)
- **ANC-E06 MVP operations.** healthz, context, ready, blocked, issues list/query/get, dependencies list, create, patch, close, reopen, comments, dependencies add, claim, release and heartbeat. Any other bd operation returns bd's 404. "Error for mvp". (Q6)
- **ANC-E07 bdc CLI.** "revisit the cli and normalize it with bd as much as possible. We will need to support bd create and a few other commands." bd verbs are run with `bd` connected to the daemon. `bdc` keeps only `bdc cache …` admin commands and `bdc daemon`. (Q7)
- **ANC-E08 Python.** The Python bindings are a thin `/v0` HTTP client. (Q8)
- **ANC-E09 MCP.** MCP is enabled in the last wave, generated from the typed operation list. (Q9)
- **ANC-E10 Shared backend crates.** "A) shared crate on crates.io"; "keeping the crate names sc-beads and sc-bd-cli. - yes"; "I think we should split sc-beads into cli and http crates (2 implementations of same trait)". On crates.io and co-owned with btit: `sc-beads` holds the btit traits, the async backend trait and the `/v0` types generated from bd's OpenAPI document; `sc-bd-cli` is the CLI implementation; `sc-bd-http` is the HTTP implementation ("sc-bd-http & sc-bd-cli"). (Q10)
- **ANC-E11 Transports.** "Cli is mvp (works today) http would only be yo remote bd server." `CliBackend` is the MVP. `HttpBackend` is used only for a configured remote bd server. The daemon never starts or supervises `bd serve`. "We can implement both backends against same trait." (Q11)
- **ANC-E12 Monty.** Monty-invoke runs scripted jobs and hooks, not bd calls. (Q12)
- **ANC-E13 Local source of truth.** "No, bd is too slow. We become source of truth locally"; "Cache allows us to work if server vpn drops or WiFi flakey." Writes commit locally and return. A durable outbox, written in the same transaction, pushes each change to bd in order and retries until bd accepts it. (Q14)
- **ANC-E14 Local IDs.** A bead created locally gets a final, bd-compatible ID (bd's hash scheme and prefix) when it is created. The ID is never remapped. (Q15)
- **ANC-E15 Scope of the cache.** "bdc only works on filtered list + bd blocking, not entire store." The cache holds configured filtered scopes plus their blocking beads, never the whole store.
- **ANC-E16 Conflicts keep both copies.** "conflicts keep both copies (don't throw away conflict)." "Dolt conflict - yes": a conflict is stored the way Dolt stores one, as base, ours and theirs rows, and is resolved by ours, theirs or a merged row. When local and bd changes collide, both versions are kept and the bead is marked in conflict. Neither version is discarded or silently overwritten. Rejected outbox writes are kept the same way. (Q16, Q17)
- **ANC-E17 Conflict hook.** "set up hook to fire on conflict to notify agent to resolve conflict." A conflict fires a configured Monty hook. The product ships a generic notification host function that runs a configured command. The owner's agent-messaging example lives in the repository's agent tooling, outside the product (ADR-BDC-0010; decision D-6).
- **ANC-E18 One daemon per bd/Dolt server.** "One daemon per bd/dolt server (multiple dolt databases)". One daemon serves every Dolt database on one bd/Dolt server, on one loopback port. Each database gets its own `bd connect` mount root (`/db/<name>`), and requests must match that database's `Bd-Project-Id`. (Q18)
- **ANC-E19 No bd hooks.** "I don't think bd hooks are used any longer." Phase E does not preserve bd hook behaviour. (Q19)
- **ANC-E20 Upstream first.** A gap in sc-runtime 0.7 becomes a request to the sc-runtime architect, not a local workaround. A temporary local copy is allowed only when it is tied to an open upstream bead. (Q21)
- **ANC-E21 Branching and mode.** A new `integrate/phase-e` is cut from develop. The phase runs in hexide-bd lite mode with the current developers. (Q22)
- **ANC-E22 Size.** "Size estimate when design finalized". A net-line estimate is set when the wave design is final, and checked at phase end. (Q23)

- **ANC-E23 BDP deferred.** "Defer". BDP (gastownhall/bdp) is not served in phase E. Later it can be an `/v-bdp` mount beside `/v0`.

## Open

- **Q13: btit architect.** Needed to negotiate the shared crate's API.
- **Upstream:** a runtime extension point for a supervised long-lived child is no longer needed (ANC-E11).
