# Anchors - phase-e

Constraints captured during planning. Each anchor is a testable statement written by the orchestrator and approved by the user; the user's verbatim words are kept beneath it as provenance. Every anchor is judged at the planning gate and again at the development gate. Edit `anchors.json`, not this file; this file is rendered.

Intent: `docs/plans/phase-e/intent.md`

| ID | Status | Summary | Stated |
| --- | --- | --- | --- |
| ANC-001 | locked |  | 2026-12-22 |
| ANC-002 | locked |  | 2026-12-22 |
| ANC-003 | locked |  | 2026-12-22 |
| ANC-004 | locked |  | 2026-12-22 |
| ANC-005 | locked |  | 2026-12-22 |
| ANC-006 | locked |  | 2026-12-22 |
| ANC-007 | locked |  | 2026-12-22 |
| ANC-008 | locked |  | 2026-12-22 |
| ANC-009 | locked |  | 2026-12-22 |
| ANC-010 | locked |  | 2026-12-22 |
| ANC-011 | locked |  | 2026-12-22 |
| ANC-012 | locked |  | 2026-12-22 |
| ANC-013 | locked |  | 2026-12-22 |
| ANC-014 | locked |  | 2026-12-22 |
| ANC-015 | locked |  | 2026-12-22 |
| ANC-016 | locked |  | 2026-12-22 |
| ANC-017 | locked |  | 2026-12-22 |
| ANC-018 | locked |  | 2026-12-22 |
| ANC-019 | locked |  | 2026-12-22 |
| ANC-020 | locked |  | 2026-12-22 |

## ANC-001

Anchor: The beads-cache workspace is generated from the sc-runtime v0.7.0 template with just new; its daemon, config, logging, transport and storage come from sc-runtime crates, not from beads-cache code.

> I am taking moving to full sc-runtime tokio app. I would generate scaffolding

Said by Rand, planning session, 2026-12-22. Status: locked. Version 1.

## ANC-002

Anchor: No phase E bead merges integrate/phase-d or carries its sc-runtime 0.5 scaffold into develop; integrate/phase-d is read as reference only.

> Abandon phase-d

Said by Rand, planning session, 2026-12-22. Status: locked. Version 1.

## ANC-003

Anchor: beads-cache pins bd 1.4.2: the store schema, the /v0 wire types and the conformance fixtures are taken from bd v1.4.2.

> Upgrade to 1.4.2 (released today)

Said by Rand, planning session, 2026-12-22. Status: locked. Version 1.

## ANC-004

Anchor: The store-sqlite migrations must reproduce the bd v1.4.2 schema (v74) table and column names; beads-cache must not ship a migration from the BD-CACHE v3 schema.

> Don't worry about current schema (migration). Current schema is reference only. I would match bd schema.

Said by Rand, planning session, 2026-12-22. Status: locked. Version 2.

## ANC-005

Anchor: The daemon must serve bd's /v0 HTTP API as defined by bd v1.4.2 internal/httpapi/spec/openapi.v0.yaml, so that stock bd connect accepts it.

> Do we could implement the same http Openapi interface?

Said by Rand, planning session, 2026-12-22. Status: locked. Version 2.

## ANC-006

Anchor: Each Dolt database is served under its own bd connect mount root /db/<name>, behaving as one bd serve project, including the Bd-Project-Id check.

> Look at how bd does this (same design)

Said by Rand, planning session, 2026-12-22. Status: locked. Version 1.

## ANC-007

Anchor: A /v0 operation the daemon does not implement is absent from GET /v0/beads/context capabilities and answers with bd's 404 problem body.

> Error for mvp

Said by Rand, planning session, 2026-12-22. Status: locked. Version 1.

## ANC-008

Anchor: bd verbs, including bd create, run through the stock bd CLI connected to the daemon; the bdc CLI holds only bdc cache and bdc daemon commands.

> revisit the cli and normalize it with bd as much as possible. We will need to support bd create and a few other commands.

Said by Rand, planning session, 2026-12-22. Status: locked. Version 1.

## ANC-009

Anchor: sc-beads defines the backend trait; sc-bd-cli and sc-bd-http are its two implementations; all three are published to crates.io and used by both beads-cache and btit.

> A) shared crate on crates.io ... I think we should split sc-beads into cli and http crates (2 implementations of same trait) ... sc-bd-http & sc-bd-cli

Said by Rand, planning session, 2026-12-22. Status: locked. Version 1.

## ANC-010

Anchor: The sc-beads backend trait is async (tokio) by default; a blocking variant exists only behind a cargo feature named sync, as in sc-storage.

> btit will use same crates/api we create. if we support both sync/async in beads trait/calls, these should be feature flagged consistent w/ sc-runtime feature flags. I expect both bdc and btit to use async (tokio) calls.

Said by Rand, planning session, 2026-12-22. Status: locked. Version 1.

## ANC-011

Anchor: sc-bd-cli is the default transport to bd; sc-bd-http is used only when a remote bd server URL is configured; the daemon never starts or supervises bd serve.

> Cli is mvp (works today) http would only be yo remote bd server.

Said by Rand, planning session, 2026-12-22. Status: locked. Version 1.

## ANC-012

Anchor: Every /v0 write must commit to the local store and return without contacting bd; the durable outbox written in that transaction delivers it to bd later.

> No, bd is too slow. We become source of truth locally. Cache allows us to work if server vpn drops or WiFi flakey.

Said by Rand, planning session, 2026-12-22. Status: locked. Version 2.

## ANC-013

Anchor: The cache never stores a bead that is neither a member of a configured scope nor a bead blocking such a member.

> bdc only works on filtered list + bd blocking, not entire store.

Said by Rand, planning session, 2026-12-22. Status: locked. Version 1.

## ANC-014

Anchor: When a local write and a bd change collide, the cache must store base, ours and theirs rows as Dolt does and must keep both versions until resolved.

> conflicts keep both copies (don't throw away conflict). Dolt conflict - yes

Said by Rand, planning session, 2026-12-22. Status: locked. Version 2.

## ANC-015

Anchor: Recording a conflict must run the configured Monty conflict hook with the conflict's issue id and its base, ours and theirs rows.

> set up hook to fire on conflict to notify agent to resolve conflict.

Said by Rand, planning session, 2026-12-22. Status: locked. Version 2.

## ANC-016

Anchor: Exactly one beads-cache daemon process, on one loopback port, must serve every Dolt database of one bd/Dolt server.

> One daemon per bd/dolt server (multiple dolt databases)

Said by Rand, planning session, 2026-12-22. Status: locked. Version 2.

## ANC-017

Anchor: Ready and blocked answers are computed at read time from issues and dependencies; the store keeps no materialized ready or blocked state.

> if claim succeeds offline, we move on. bd ready is a calculated number, not saved to db.

Said by Rand, planning session, 2026-12-22. Status: locked. Version 1.

## ANC-018

Anchor: The phase E daemon must serve only the /v0 protocol; BDP (gastownhall/bdp) and any /v-bdp mount are out of scope.

> Defer

Said by Rand, planning session, 2026-12-22. Status: locked. Version 3.

## ANC-019

Anchor: Phase E records are new REQ, NFR and ADR records written by the req-author agent after plan approval; no pre-phase-E record is edited into a phase E record.

> I would remove and rewrite records. Use req-authoring agent in new judge-jev ... All records raptor compliant ... Make sure plan is written before starting records

Said by Rand, planning session, 2026-12-22. Status: locked. Version 1.

## ANC-020

Anchor: No phase E module boundary, trait, crate layout or data flow may be justified by its existence in the pre-phase-E crates; that code is consulted only for working implementations and tests of individual modules.

> current design is 'reference only' and is to be used for working implementations and test of specific modules, NOT something we are refactoring. It is important that zero architectural intertial from current code in crates influance architect of what we are building.

Said by Rand, planning session, 2026-12-22. Status: locked. Version 1.
