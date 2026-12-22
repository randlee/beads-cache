# Phase E records vs. the owner's design

Records checked: `origin/docs/phase-e-records:docs/records/` (32 files). Authority: discussion.md §0 and §2.1, the owner decisions of 2026-12-22 (D-4 confirmed with 1 h idle close and reopen on next request; D-6 conflict hook as a consumer extension point; D-7 still open), then anchors.json ANC-001..020. plan.md was not treated as authority.

Verdicts: **consistent**, **contradicts** (the record says something the owner ruled against), **missing** (an owner item that belongs in this record is absent), **extra** (an obligation with no owner or anchor basis).

## Table 1: per record

| Record | Verdict | Evidence (record line / owner line, section) |
|---|---|---|
| ADR-BDC-1101 | **contradicts** | Record: "beads-cache shrinks from about 67k to about 38k source lines." Owner: "23. Size estimate when design finalized" (§0.2 #23, §2.1). The design is not final, so a size figure in an approved ADR goes against the owner's ruling. Everything else (regenerate, phase D abandoned, reference only) matches "I would generate scaffolding", "Abandon phase-d" and ANC-020 (§2.1). |
| ADR-BDC-1102 | consistent | Record: "Serve bd's `/v0` API on one daemon, with a `/db/<name>` mount for each Dolt database." Owner: "18. One daemon per bd/dolt server (multiple dolt databases)", "3. Look at how bd does this (same design)", "2. Defer" for BDP (§0.2, §0.3, §0.4). |
| ADR-BDC-1103 | consistent | Record: "The cache is the local source of truth … A durable outbox committed in the same transaction". Owner: "5. No, bd is too slow.  We become source of truth locally"; "Cache allows us to work if server vpn drops or WiFi flakey" (§0.1, §0.2). |
| ADR-BDC-1104 | consistent (minor extra) | Record: "Store each conflict as base, ours and theirs rows, as Dolt does". Owner: "16-17 conflicts keep both copies"; "Dolt conflict - yes" (§2.1). Minor extra: "The local version is served while a conflict is open". That came from the architect's round-5 proposal, which the owner answered only with "Dolt has conflict resolution" (§0.3 #4). It has no owner basis, though it does not contradict any owner ruling. |
| ADR-BDC-1105 | consistent (minor missing) | Record: "Use sc-bd-cli as the default transport … sc-bd-http only for a configured remote bd server. The daemon never supervises bd serve." Owner: "Cli is mvp (works today) http would only be yo remote bd server"; "Why would we need to run bd serve?" (§0.2, §2.1). Minor missing: the owner's request "use Monty-invoke to call bd (fast) if possible" (§0.1 #8) was declined, but this ADR doesn't list it as a rejected alternative. |
| ADR-BDC-1106 | consistent | Record: "sc-beads for the backend trait, sc-bd-cli … sc-bd-http … Publish all three … async by default, with a sync feature." Owner: "split sc-beads into cli and http crates (2 implementations of same trait)", "1. sc-bd-http & sc-bd-cli", D-3 "feature flagged consistent w/ sc-runtime … async (tokio)" (§2.1). Caveat: Q13 ("btit tomorrow") is still open, so btit has not yet agreed to this ADR. |
| ADR-BDC-1107 | **missing** (D-6 not reflected) | Record: "The conflict hook runs a generic configured notify command"; "Sources: ANC-015 and D-6 (recommended)". Owner D-6 (today): the hook is a consumer extension point like cron, made of a configured sc-invoke job plus configured commands through a generic `run` host function. The product ships no hook script and names no consumer. The first consumer's hook lives in `.sc/` and does atm-send via monty-invoke. The record only partly matches: it is consumer-neutral, but it describes a single "notify command" rather than a configured sc-invoke (Monty) job with a generic run host function. It also does not say that the product ships no hook script, and it still cites D-6 as "recommended" rather than decided. Owner's original words: "Monty hook send atm message.  This is example in sc-runtime" (§0.2 #16-17). |
| NFR-BDC-1101 | consistent | Record: "`/v0` reads/writes MUST be answered from the local store without waiting on bd". Owner: "We become source of truth locally"; "work if server vpn drops" (§0.1, §0.2). |
| NFR-BDC-1102 | consistent | Record: "every acknowledged write with its outbox entry in its preserved state … refused or conflict entries are not sent again". Owner: "durable outbox" (§0.2 #14, accepted "1-15 yes") and "keep both copies" (§0.2 #16-17). The refused-entry rule follows the bc-lead ruling (§2.2) and the architect's ruling (§2.5). |
| NFR-BDC-1103 | consistent | Record: "Tests MUST drive logic with controlled inputs without sleeps, real time, races, event-loop ordering or load." Owner: global CLAUDE.md, "Flaky tests are prohibited by design". (§5 #12 notes that the plan skips template tests instead of redesigning them. That gap is in the plan, not in this record.) |
| REQ-BDC-1101 | consistent (minor extra) | Record: "generated from the sc-runtime v0.7.0 template … with `just new`". Owner: "I would generate scaffolding", "full sc-runtime tokio app" (§2.1); ANC-001. Minor extra: "at commit `23f4e0c`" and "`db=sqlite`, `mcp=true`, `cron=true` and `ui=none`" come from the plan. They have no owner or anchor basis, though they don't conflict with anything. |
| REQ-BDC-1102 | consistent | Record: "The store schema MUST be taken from bd v1.4.2 … wire types … conformance fixtures". Owner: "7. Upgrade to 1.4.2"; 0.2 #4 accepted (§0.1, §2.1); ANC-003. |
| REQ-BDC-1103 | **contradicts** (by implication) | Record: "MUST reproduce the table and column names of bd v1.4.2 schema v74 for `issues` …". bd v74 `issues` carries the materialized `is_blocked` column (§5 #5, §5.1 #11). Owner D-1: "bd ready is a calculated number, not saved to db" (§2.1); ANC-017. Requiring every v74 column name to be reproduced forces stored blocked state. The record needs an `is_blocked` exclusion to agree with the owner and with REQ-BDC-1114. The "no BD-CACHE v3 migration" line matches "Don't worry about current schema (migration)" (§0.2 #20). |
| REQ-BDC-1104 | consistent | Record: "The daemon MUST serve `/v0` according to bd v1.4.2's … openapi.v0.yaml … Stock bd v1.4.2 `bd connect` MUST accept the daemon." Owner: "Do we could implement the same http Openapi interface?" (§2.1); 0.2 #5 accepted. |
| REQ-BDC-1105 | consistent | Record: "serve all of its Dolt databases in exactly one process on one loopback port"; "`/db/<name>` mount root"; "`project_mismatch`". Owner: "One daemon per bd/dolt server (multiple dolt databases)"; "Look at how bd does this (same design)" (§0.2 #18, §0.3 #3). |
| REQ-BDC-1106 | consistent (minor missing) | Record: the capability list "ready.list, blocked.list, issues.list, issues.query, issues.get, issues.create, issues.update, issues.close, issues.reopen, issues.addComment, dependencies.list, dependencies.add, issues.claim, issues.release, issues.heartbeat" plus bd's 404. Owner: 0.2 #6 accepted ("1-15 yes"); "6. Error for mvp" (§0.1). Minor missing: the "Health and capability: healthz, context" endpoints in 0.2 #6. `context` appears only as the place capabilities are listed, and no record requires `/healthz` to be served. |
| REQ-BDC-1107 | consistent | Record: "`bdc` MUST expose only the `bdc cache` and `bdc daemon` command groups … including `bd create` … stock bd CLI connected to the daemon". Owner: 0.2 #7 accepted; "We will need to support bd create" (§1 #5); ANC-008. |
| REQ-BDC-1108 | consistent | Record: "The daemon MUST answer a /v0 write without contacting bd … outbox entry … same transaction". Owner: "We become source of truth locally"; 0.2 #14 accepted (§2.1). |
| REQ-BDC-1109 | consistent | Record: "MUST NOT send an outbox entry again after bd refuses it or its precondition fails". Owner 0.2 #14 accepted "retrying until accepted", which bc-lead narrowed to unavailable writes (§2.2). The narrowing serves the owner's "don't throw away conflict" (§0.2 #16-17), so this is not a contradiction. The ordering ("in order") matches 0.2 #14. |
| REQ-BDC-1110 | consistent | Record: "If bd already holds the id when the create is delivered, the create MUST be recorded as a conflict." Owner D-2: "(a) conflict"; 0.2 #15 accepted (§2.1). |
| REQ-BDC-1111 | consistent, but held on D-7 | Record: "A bead stored in the cache MUST be a member of a configured scope or block such a member". Owner: "bdc only works on filtered list + bd blocking, not entire store" (§0.2); ANC-013. D-7 (a local write that creates or moves an issue outside every scope) is still open, so the record cannot be final. This is correctly held. |
| REQ-BDC-1112 | consistent | Record: "store base, ours and theirs rows as Dolt does … keep both versions … ours, theirs or a merged row". Owner: "conflicts keep both copies"; "Dolt conflict - yes" (§2.1). |
| REQ-BDC-1113 | **missing** (D-6 not reflected), minor extra | Record: "MUST invoke the configured Monty conflict hook with the conflict's issue id and its base, ours and theirs rows." This matches ANC-015 and "hook to fire on conflict to notify agent … (Monty hook send atm message …)" (§0.2 #16-17). Missing from D-6 (today): the hook runs as a configured sc-invoke job, its commands go through a generic `run` host function, and the product ships no hook script. Extra: "A conflict hook that fails or times out MUST NOT stop outbox delivery" is an architect ruling (§2.5) with no owner or anchor words behind it. It is benign. |
| REQ-BDC-1114 | consistent | Record: "computed at read time … MUST NOT keep materialized ready or blocked state." Owner D-1: "bd ready is a calculated number, not saved to db" (§2.1); ANC-017. This conflicts internally with REQ-BDC-1103 (see above). |
| REQ-BDC-1115 | consistent (minor extra) | Record: "async on Tokio by default … gated by the Cargo feature `sync`". Owner D-3: "feature flagged consistent w/ sc-runtime feature flags.  I expect both bdc and btit to use async (tokio) calls" (§2.1). Minor extra: the fixed method list "`context`, `list_scope`, `get_many`, `dependencies` and `apply`" comes from the plan. It has no owner basis, it has not been reviewed by btit (Q13 open: "btit tomorrow"), and it risks the inertia ANC-020 forbids if it was carried over from the old sc-beads. |
| REQ-BDC-1116 | consistent | Record: "`sc-bd-cli` MUST implement the `sc-beads` backend trait by running the `bd` CLI with `--json` … no remote bd server URL configured → `sc-bd-cli`". Owner: "Cli is mvp (works today)"; "2 implementations of same trait" (§2.1). |
| REQ-BDC-1117 | consistent | Record: "only when a remote bd server URL is configured … MUST NOT start or supervise a `bd serve` process." Owner: "http would only be yo remote bd server"; "Why would we need to run bd serve?" (§2.1). |
| REQ-BDC-1118 | consistent | Record: "HTTP client of the daemon's `/v0` API … MUST NOT contain cache, store or sync logic." Owner: 0.2 #8 accepted ("1-15 yes"). |
| REQ-BDC-1119 | consistent | Record: "Every MCP tool … generated from the typed admin operation list registered with sc-runtime." Owner: 0.2 #9 "MCP … generated from the typed operation list" accepted. ("admin" is a narrowing taken from the plan. It does not conflict, because bd verbs reach the daemon through `/v0`.) |
| REQ-BDC-1120 | **missing** (D-4 partly reflected) | Record: "MUST be closed after 1 hour with no request for that database"; "opened on the first request". The 1 h close now matches today's D-4. Missing: "the next request reopens it". The record says only "opened on the first request", so reopening after an idle close is not required. The rationale is stale: "uses the recommended one-hour idle-close value; if the owner changes that decision, this record is rewritten." Owner (§2.1 D-4): "I think one per database would offer best write performance … 30-50 remote dolt db … 5-10 are active over any 1-hour timeline". |
| REQ-BDC-1121 | consistent (derived) | Record: "record an after-edge from its outbox entry to the pending outbox create of every locally created issue it references". This is an architect ruling (§2.2, `cache_outbox_after`) that makes the owner-accepted "pushes each change to bd in the background, in order" (§0.2 #14) work across issues. It has no direct owner words, but it is required by an owner item. |
| REQ-BDC-1122 | extra (benign) | Record: "Resolving a conflict MUST set its outbox entry to state `resolved` … sent with theirs' revision as its expected revision." This comes from an architect ruling at 20:25 (§2.5) with no owner or anchor words. It is compatible with "Dolt conflict - yes" (Dolt resolution then continues from theirs). |

## Table 2: the 48 merged items in section 0, and the records that carry them

| Item | Content | Record(s) | Note |
|---|---|---|---|
| 0.1 #1 | Fresh sc-runtime 0.7 scaffolding | REQ-1101, ADR-1101 | |
| 0.1 #2 | Shared crate on crates.io with btit | ADR-1106 | |
| 0.1 #3 | CLI shape (superseded by 0.2 #7) | REQ-1107 | |
| 0.1 #4 | v1 verbs | REQ-1106 | |
| 0.1 #5 | Local source of truth, not bd write-through | ADR-1103, REQ-1108, NFR-1101 | |
| 0.1 #6 | Unsupported verbs error | REQ-1106 (bd's 404) | |
| 0.1 #7 | bd 1.4.2 | REQ-1102, REQ-1104 | |
| 0.1 #8 | Monty-invoke to call bd if possible | none | Declined, with the owner's "1-15 yes". ADR-1105 should list it as a rejected alternative. The promised benchmark doesn't exist (§5 #8). |
| 0.2 #1 | Full sc-runtime 0.7 app | REQ-1101, ADR-1101 | |
| 0.2 #2 | Fresh scaffold, old crates reference only (ANC-020) | ADR-1101, REQ-1101 | |
| 0.2 #3 | Phase D reference only | ADR-1101 | |
| 0.2 #4 | Pin 1.4.2, schema, contract corpus | REQ-1102, REQ-1103 | REQ-1103 conflicts with D-1 over `is_blocked` |
| 0.2 #5 | Serve `/v0`, `bd connect` | REQ-1104, ADR-1102 | |
| 0.2 #6 | MVP ops | REQ-1106 | `healthz` not required by any record |
| 0.2 #7 | `bdc` = cache + daemon only | REQ-1107 | |
| 0.2 #8 | Python thin client | REQ-1118 | |
| 0.2 #9 | MCP last wave from typed ops | REQ-1119 | "last wave" is plan timing; no record is needed for it |
| 0.2 #10 | Shared crates | ADR-1106, REQ-1115, REQ-1116, REQ-1117 | |
| 0.2 #11 | CLI default, HTTP only if configured, no `bd serve` supervision | ADR-1105, REQ-1116, REQ-1117 | |
| 0.2 #12 | Monty only for jobs and hooks | REQ-1113 (partly), ADR-1107 (partly) | Both need today's D-6 (sc-invoke job and generic run host) |
| 0.2 #13 | btit architect | none | Process item, still open. No record needed, but ADR-1106 and REQ-1115..1117 await the btit review |
| 0.2 #14 | Local commit plus durable ordered outbox | ADR-1103, REQ-1108, REQ-1109, REQ-1121, NFR-1102 | |
| 0.2 #15 | Local bd-hash ids, never remapped | REQ-1110 | |
| 0.2 #16 | Keep both copies on conflict | ADR-1104, REQ-1112 | |
| 0.2 #17 | Don't roll back refused writes; hook notifies an agent | REQ-1109, REQ-1113, ADR-1107 | Hook mechanics are missing D-6 |
| 0.2 #18 | One daemon per bd/Dolt server | REQ-1105, ADR-1102 | |
| 0.2 #19 | bd hooks not used | ADR-1107 (Alternative 4 only) | Adequate; no obligation is needed |
| 0.2 #20 | No migration; match bd schema | REQ-1103 | |
| 0.2 #21 | Upstream first (pyr@run) | none | Process rule. A record (ADR or NFR) should arguably carry it, since it constrains code ("no local workaround unless tied to an upstream bead"). The hook's run host function may be such a case. |
| 0.2 #22 | `integrate/phase-e`, lite mode | none | Process; no record needed |
| 0.2 #23 | Size estimate when design final | none correct | **ADR-1101 contradicts it** by stating ~38k |
| 0.3 #1 | btit tomorrow | none | Process (see 0.2 #13) |
| 0.3 #2 | Crate names (existing crates) | ADR-1106 | |
| 0.3 #3 | Multi-db "same design" as bd | REQ-1105, ADR-1102 | |
| 0.3 #4 | Dolt conflict model, no invented label | ADR-1104, REQ-1112 | No `bdc:conflict` label appears; good |
| 0.3 #5 | Phase D beads superseded | none | Process; no record needed |
| 0.3 #6 | No bd formula pour; sc-compose pour post-MVP | none | Process; no record needed |
| 0.4 #1 | Abandon phase D | ADR-1101 | |
| 0.4 #2 | Path per database | REQ-1105, ADR-1102 | |
| 0.4 #3 | Conflicts stored the Dolt way | REQ-1112, ADR-1104 | |
| 0.4 #4 | Keep names sc-beads, sc-bd-cli | ADR-1106 | |
| 0.4 #5 | Split into cli and http implementations of one trait | ADR-1106, REQ-1115, REQ-1116, REQ-1117 | |
| 0.4 #6 | BDP deferred | ADR-1102 (ANC-018) | |
| 0.5 #1 | D-1: offline claim stands; ready computed | REQ-1114 (ready); the offline claim is covered only generically by REQ-1108 | **Gap:** no record says what happens when bd later refuses an offline claim ("we move on"). Whether that becomes a kept refused entry (REQ-1109) or a conflict is unstated. A record should say it. |
| 0.5 #2 | D-2: id collision is a conflict | REQ-1110 | |
| 0.5 #3 | D-3: one API, async default, `sync` feature | REQ-1115, ADR-1106 | |
| 0.5 #4 | D-4: one SQLite file per db (plus today: 1 h idle close, reopen) | REQ-1120 | Reopen missing; rationale stale |
| 0.5 #5 | D-5: four waves 1-4 | none | Process; no record needed |

## Notes

- plan.md differs from the owner in two places that reached the records: the ~38k size target (ADR-1101) and copying the v74 columns, including `is_blocked`, unchanged (REQ-1103). The owner wins in both.
- D-7 is still open, so REQ-BDC-1111 is held correctly. Its strict membership rule will need an exception for pending local creates under the recommended option (a).
