# Phase E planning discussion: recovered context

Source: Claude Code transcript `f4f50842-a4de-46ac-8640-56431cc21d8c.jsonl` (arch-bdc@beads-cache, 2026-12-12 to 2026-12-22).
Recovered from the raw JSONL: user turns, queued commands, ATM `atm read` bodies, `atm send` texts, subagent reports and the architect's own replies.
Timestamps are UTC. "Owner" means Rand. ATM envelopes are omitted, but their decision content is kept.
The context compaction happened at 2026-12-22T19:44:53Z. Everything before that time was available to the architect after compaction only as a summary.

---

## 0. Overview lists the owner approved (verbatim), with replies and merged final lists

These are the architect's "what we need to do" lists that the owner answered with approval plus adjustments. Each list is quoted verbatim from the assistant text, then the owner's reply verbatim, then the merged list. "Line" refers to the extracted assistant-text file built from the transcript; the timestamp identifies the message in the JSONL.

### 0.1 Intake round 2 (CLI, backend, writes)

**Assistant list** (2026-12-22T07:52:07Z, transcript asst block lines 169-179):

````text
**Intake round 2:** answer "yes" to accept a recommendation, or give your own answer.

1. **Scaffolding:** generate a fresh sc-runtime 0.7 workspace from the template, and move our domain code into it. Not transforming the current workspace. *Your stated choice; I'll anchor it as "I would generate scaffolding" unless you want other wording.*
2. **bd backend:** option A, a shared async crate co-owned with btit. I negotiate the details with btit's architect during planning, and the backend is not regenerated from the template. *Recommended: yes.*
3. **CLI shape:** `bdc` mirrors bd's command names, flags and `--json` output for every verb it supports. A script written against `bd <verb>` should work against `bdc <verb>` unchanged. Cache-only commands (scopes, sync, cron, daemon) live under a `bdc cache …` namespace so they never collide with bd. *Recommended: yes.*
4. **Verbs for v1:** reads `show`, `list`, `ready`, `blocked`, `dep list`, served from the cache; writes `create`, `update`, `close`, `dep add`, passed through to bd and then refreshed into the cache. What else is in "a few other commands"? Possibly `comment`, `label`, `reopen`, `search`?
5. **Writes:** they always go through bd, which stays the source of truth. The daemon runs `bd create` and the others, then refreshes the affected rows before returning, so a read right after a write sees it. *Recommended: yes.* The alternative is writing to the cache first and syncing to bd afterwards, which is much harder.
6. **Unsupported verbs:** for any bd verb `bdc` doesn't implement, do we exit with an error naming the verb, or quietly hand it to `bd`? *Recommended: exit with an error*, so it's always clear what the cache served.
7. **Output fidelity:** `--json` output matches bd 1.3.x field for field for the verbs we support, and the conformance test compares against recorded bd output rather than a live bd. *Recommended: yes.*

The open questions from round 1 still need answers too: old data (BD-CACHE v3 migration versus rebuilding the cache), Python as a thin client, MCP in the last wave, and the size goal.
````

**Owner reply** (2026-12-22T07:59:16Z):

> "A) shared crate on crates.io / We should use Monty-invoke to call bd (fast) if possible / 1. Yes / 2. Yes / 3. Yes / 4. Your initial list is a good start / 5. No, bd is too slow.  We become source of truth locally / 6. Error for mvp / 7. Upgrade to 1.4.2 (released today)"

**Merged final list 0.1** (later items in 0.2 supersede some of these):
1. Generate fresh sc-runtime 0.7 scaffolding and move domain code into it.
2. bd backend = shared async crate on crates.io, co-owned with btit ("A) shared crate on crates.io").
3. CLI shape: accepted, later superseded by 0.2 #7 (bd verbs via `bd connect`; `bdc` keeps only `bdc cache …`/`bdc daemon`).
4. v1 verbs: show, list, ready, blocked, dep list; create, update, close, dep add ("a good start"; expanded in 0.2 #6).
5. **Owner changed:** writes do NOT go through bd synchronously: "bd is too slow. We become source of truth locally".
6. Unsupported verbs: error ("Error for mvp").
7. **Owner changed:** fidelity target is bd **1.4.2**, not 1.3.x.
8. **Owner added:** "use Monty-invoke to call bd (fast) if possible" (later declined by the architect; see 0.2 #12).


### 0.2 "All open questions, with recommendations" (the 23-item overview)

**Assistant list** (2026-12-22T08:18:55Z, asst block lines 364-418):

````text
## All open questions, with recommendations

Reply "yes" to accept all of them, or give the number and your answer.

**Shape of the app**
1. **Goal:** "beads-cache becomes a full sc-runtime 0.7 tokio application generated from the template; every local runtime, storage, transport and process-supervision layer is replaced by sc-runtime." *Yes.*
2. **How we get there:** generate fresh scaffolding and move the domain code into it, keeping the old crates only as a reference until each part is moved. *Yes.*
3. **Phase D:** don't land it separately; use it only as a reference for how the daemon is put together. *Yes.*
4. **bd version:** pin bd 1.4.2. Regenerate the strict row types from its `bd schema`, and use its contract corpus as the reference outputs for tests. *Yes.*

**Server and CLI**

5. **Server API:** the daemon serves bd's `/v0` API, pinned to bd 1.4.2's OpenAPI document, using pyr's approach. It advertises only what it implements through `/v0/beads/context`, and stock `bd connect` is a supported client. *Yes.*
6. **MVP operations:**
   - **Health and capability:** healthz, context.
   - **Reads:** ready, blocked, issues list, query and get, dependencies list.
   - **Writes:** create, patch, close, reopen, comments, dependencies add.
   - **Agent operations:** claim, release, heartbeat.
   - Anything else answers with bd's 404. *Yes.*
7. **`bdc` CLI:** only the `bdc cache …` admin commands and `bdc daemon`. For bd verbs, users run `bd` connected to us. *Yes.*
8. **Python bindings:** a thin `/v0` HTTP client with no logic of its own. *Yes.*
9. **MCP:** turn it on in the last wave, generated from the typed operation list. *Yes.*

**bd backend**

10. **Shared crate on crates.io**, owned jointly with btit. It holds:
    - the btit traits;
    - the async backend trait;
    - the `/v0` types generated from bd's OpenAPI document, used both by our server and by our HTTP client;
    - `CliBackend`;
    - `HttpBackend`.

    The working name is `beads-backend`, and the final name is your call. *Yes.*
11. **Transport:** `CliBackend` by default. `HttpBackend` only when a `bd serve` URL is configured. We never start or supervise `bd serve`. *Yes, as explained above.*
12. **Monty-invoke:** only for scripted jobs and policies such as hooks and sync rules, not for calling bd. *Yes.*
13. **btit's architect:** who is it, or which ATM team? *Your answer needed.* I negotiate the shared crate's API with them before cutting beads.

**Local source of truth**

14. **Writes:** they commit to the local store and return immediately. A durable outbox, written in the same transaction, pushes each change to bd in the background, in order, retrying until it's accepted. *Yes.*
15. **New bead IDs:** generated locally with bd's hash scheme and prefix, so they're final at once and never remapped. *Yes.*
16. **Conflicts:** on sync we compare versions.
    - Edits to different fields merge automatically.
    - When both sides changed the same field, bd wins and the bead is flagged in `bdc cache conflicts`.
    - Nothing is silently overwritten. *Yes.*
17. **Writes bd refuses permanently:** the outbox entry is marked failed, the local change is rolled back to bd's state, and the failure shows in `bdc cache outbox`. *Yes.*
18. **Scope:** one daemon per bd workspace per machine. Other machines see changes after they reach bd and Dolt sync. *Yes.*
19. **bd hooks:** they still fire, because writes reach bd through the CLI. If we later push through HTTP, hooks won't fire for those writes, and we'd note that then. *Yes.*

**Data, routing and size**

20. **Existing cache:** a one-time migration from BD-CACHE v3 into the new SQL schema, since local data now matters. Cron schedules are rewritten for sc-cron 0.7. *Yes.*
21. **Upstream gaps:** anything sc-runtime 0.7 lacks becomes a request to pyr@run, not a local workaround. A temporary local copy is allowed only when it's tied to an open upstream bead. *Yes.*
22. **Branches:** a new `integrate/phase-e` cut from develop, and lite mode with your current developers. *Yes.*
23. **Size goal:** net source lines down at least 30% from today's ~67k, checked at phase end. The outbox and the `/v0` server are new code, which the goal has to absorb. *Yes.*
````

**Owner reply** (2026-12-22T08:35:07Z):

> "Cli is mvp (works today) http would only be yo remote bd server.  Cache allows us to work if server vpn drops or WiFi flakey.  I do not see a lot of edits occurring on both sides of a subset of bd.  (bdc only works on filtered list + bd blocking, not entire store). / 1-15 yes / 16-17 conflicts keep both copies (don't throw away conflict).  We will want to set up hook to fire on conflict to notify agent to resolve conflict.  (Monty hook send atm message.  This is example in sc-runtime) / 18. One daemon per bd/dolt server (multiple dolt databases) / 19. I don't think bd hooks are used any longer. / 20. Don't worry about current schema (migration).  Current schema is reference only.  I would match bd schema. / 21. Yes / 22 y / 23. Size estimate when design finalized"

**Merged final list 0.2** (owner: "1-15 yes", then adjustments to 16-23):
1. Goal: full sc-runtime 0.7 tokio app generated from the template; every local runtime, storage, transport and supervision layer replaced.
2. Fresh scaffolding; old crates are reference only until ported (strengthened later by ANC-020: reference only, zero inertia).
3. Phase D not landed; reference only (later "Abandon phase-d").
4. Pin bd 1.4.2; strict row types from its schema; contract corpus as reference outputs.
5. Serve bd `/v0` pinned to 1.4.2 spec with pyr's seams; advertise only what is implemented; stock `bd connect` supported.
6. MVP ops: healthz, context; ready, blocked, issues list/query/get, dependencies list; create, patch, close, reopen, comments, dependencies add; claim, release, heartbeat; everything else bd's 404.
7. `bdc` = `bdc cache …` + `bdc daemon` only; bd verbs via bd connected to us.
8. Python = thin `/v0` HTTP client.
9. MCP on in the last wave, from the typed op list.
10. Shared crate(s) on crates.io with btit traits, async trait, `/v0` types, CLI and HTTP backends (later split into sc-beads / sc-bd-cli / sc-bd-http).
11. CLI backend by default; HTTP only when a `bd serve` URL is configured; never start or supervise `bd serve`.
12. Monty only for scripted jobs and hooks, not for calling bd.
13. btit architect: open ("btit tomorrow").
14. Writes commit locally and return; durable outbox in the same transaction pushes in order, retrying until accepted (narrowed by bc-lead: only unavailable writes retry).
15. Local bd-hash IDs, final at once, never remapped.
16-17. **Owner changed:** conflicts keep both copies, nothing thrown away (replaces "bd wins" and "roll back to bd's state"); **owner added:** a hook fires on conflict to notify an agent ("Monty hook send atm message").
18. **Owner changed:** one daemon per bd/Dolt server, serving multiple Dolt databases.
19. **Owner changed:** bd hooks are not used; no bd-hook behaviour preserved.
20. **Owner changed:** no migration from the current schema; current schema reference only; match bd's schema (cron-schedule rewrite falls away with it).
21. Upstream first: sc-runtime gaps go to pyr@run; a temporary local copy only when tied to an open upstream bead.
22. New `integrate/phase-e` from develop; lite mode with current developers.
23. **Owner changed:** size estimate set when the design is final (no fixed 30% target).
Context added by owner: offline is the reason ("work if server vpn drops or WiFi flakey"); few two-sided edits expected; "bdc only works on filtered list + bd blocking, not entire store".


### 0.3 Round 5

**Assistant list** (2026-12-22T08:35:48Z, asst block lines 431-437):

````text
**Round 5:** three of these come out of your answers, and two were already open. "Yes" accepts my recommendation.

1. **btit's architect (Q13):** who is it, or which ATM team? I need them to agree the shared crate's API before I cut beads. *Your answer needed.*
2. **Name of the shared crate:** `beads-backend`? *Your call.*
3. **Several Dolt databases behind one daemon:** a `bd connect` URL points at a single workspace. I recommend serving each database under its own prefix, such as `http://127.0.0.1:<port>/db/<name>/v0/…`. Each workspace runs `bd connect` against its own prefix. *Yes?* I'll check that bd 1.4.2's `connect` accepts a base URL with a path before locking this in.
4. **What clients see during a conflict:** bd's `/v0` has no idea of a conflict. I recommend that `/v0` keeps serving the local version and adds a label to the bead, such as `bdc:conflict`, so `bd list --label bdc:conflict` finds it. bd's version is kept in a conflicts table. An agent resolves it with `bdc cache conflicts resolve <id> --keep local|remote|merged`, which clears the label and queues the result. *Yes?*
5. **Phase D's open beads** (`bdc-vqt.1`–`.3`, still open): supersede them with the Phase E epic once the plan is poured. *Yes?*
````

**Owner reply** (2026-12-22T08:44:16Z):

> "1. btit tomorrow / 2. Don't shared crates already exist? / 3. Look at how bd does this (same design) / 4. Dolt has conflict resolution.  bd server is backed by dolt. / 5. Do we want to merge phase-d first or abandon? / Note: don't worry about pour, I already rewrote an improved pour vs. bd primitive pour in sc-compose we will use this post mvp."

**Merged final list 0.3:**
1. btit architect: discussed "tomorrow" (still open as Q13).
2. Shared crate name: owner asked "Don't shared crates already exist?" Answer: not on crates.io; publish sc-beads/sc-bd-cli. Names kept (0.4).
3. Several databases: "Look at how bd does this (same design)" → one daemon, one port, `/db/<name>` mount per database with `Bd-Project-Id` check (settled 08:53).
4. Conflicts: "Dolt has conflict resolution" → base/ours/theirs, resolved by ours/theirs/merged (no `bdc:conflict` label invention).
5. Phase D beads: owner asked merge or abandon → abandoned (0.4); bdc-vqt closed as superseded.
6. **Owner added:** do not use the bd formula pour; owner's sc-compose pour comes post-MVP.


### 0.4 Pending yes/no list, then the crate-split questions

**Assistant list** (2026-12-22T08:53:19Z (asst lines 505-509) and 09:00:41Z (asst lines 538-540)):

````text
Still waiting on your yes or no:
- abandoning Phase D;
- one daemon with a path per database (above);
- conflicts stored the Dolt way: base, ours and theirs, resolved with `--ours`, `--theirs` or a merged row;
- keeping the crate names `sc-beads` and `sc-bd-cli`.

(09:00:41Z)
**Crate split:** `sc-beads` keeps the trait and types, `sc-bd-cli` is the CLI implementation, and a new crate is the HTTP implementation. Two questions:
1. **Name of the HTTP crate:** `sc-bd-http`? *Recommended.*
2. **BDP:** defer it until after the MVP, as an `/v-bdp` mount? *Recommended: yes.*
````

**Owner reply** (2026-12-22T08:59:54Z):

> "Abandon phase-d / Does path-per-db match bd openapi? / Dolt conflict - yes / keeping the crate names sc-beads and sc-bd-cli. - yes / I think we should split sc-beads into cli and http crates (2 implementations of same trait) / Question:  is bd openapi similar/same as https://github.com/gastownhall/bdp/blob/main/specs/generated/openapi/core.openapi.json"
>
> 2026-12-22T09:05:59Z: "1. sc-bd-http & sc-bd-cli / 2. Defer"

**Merged final list 0.4:**
1. Abandon phase D.
2. One daemon with a path per database (owner asked whether it matches bd's OpenAPI; answer yes: no `servers` root, `/v0` under the mount root).
3. Conflicts stored the Dolt way.
4. Keep crate names `sc-beads` and `sc-bd-cli`.
5. **Owner added:** split into two implementations of the same trait: `sc-bd-cli` and `sc-bd-http`, trait in `sc-beads`.
6. BDP deferred (answer: BDP is a different protocol from bd `/v0`).


### 0.5 Plan decisions D-1..D-5

**Assistant list** (2026-12-22T09:30:44Z, asst block lines 631-636):

````text
**Decisions for you**, in `<decision>|<recommended>|<options>` form:
- **D-1** Claims while offline | the claim succeeds locally, and if bd refuses it later, that becomes a conflict and fires the hook | (a) local, then conflict; (b) claims need bd online, otherwise 503; (c) local only, never pushed
- **D-2** A locally generated ID that collides in bd | treat it as a conflict and keep both copies | (a) conflict; (b) silently remap, which breaks ANC-E14; (c) generate IDs only while online
- **D-3** btit's sync trait, `dolt.rs` and `locks.rs` | keep them unchanged for btit and decide in tomorrow's btit meeting | (a) keep; (b) publish them but drop them from bdc; (c) delete
- **D-4** SQLite files | one file per database | (a) one per database; (b) one shared file
- **D-5** Phase shape | four waves, 0 to 3 | (a) four; (b) merge wave 0 into wave 1
````

**Owner reply** (2026-12-22T18:36:30Z):

> "decisions: / d-1 - if claim succeeds offline, we move on.  bd ready is a calculated number, not saved to db. / d-2 - (a) conflict / d-3 - btit will use same crates/ape we create.  if we support both sync/async in beads trait/calls, these should be feature flagged consistent w/ sc-runtime feature flags.  I expect both bdc and btit to use async (tokio) calls. / d-4 - hmm, I think one per database would offer best write performance.  I do not expect a lot of writes to be occurring.  thoughts?  we may be supporting 30-50 remote dolt db (single server), however generally no more than 5-10 are active over any 1-hour timeline / d-5 4 waves is acceptable 1-4.  what is wave-0?  scratch work done before we start?"

**Merged final list 0.5:**
1. D-1: an offline claim stands ("we move on"); **owner added:** ready is calculated, never stored.
2. D-2: a colliding local id is a conflict.
3. D-3 **owner changed:** one crate API for btit and bdc; async (tokio) by default; any sync variant feature-flagged consistently with sc-runtime (`sync`).
4. D-4: one SQLite file per database; owner asked "thoughts?" (30-50 dbs, 5-10 active/hour); architect proposed 1 h idle close: **not confirmed by owner**.
5. D-5: four waves numbered 1-4; owner asked what wave 0 is (later: "you can split off scratch work w/ bct/bcl/background agents").


**Section 0 item count:** 0.1: 8, 0.2: 23, 0.3: 6, 0.4: 6, 0.5: 5, so **48 merged items** (several in 0.1 are superseded by 0.2).

---

## 1. Owner statements, verbatim, in order

Typos are kept as written. Pasted answer blocks are quoted whole.

| # | Time (UTC) | Words |
|---|---|---|
| 1 | 2026-12-12T01:07:35 | (ATM welcome from alpha-prime: "you are arch-bdc@beads-cache, role=architect … Reply one line confirming identity, role and model, and what you understand your architecture remit to be for beads-cache.") |
| 2 | 12-22T07:40:57 | "Can you assume hexide-bd-architect role (on worktree) and start planning phase-<next> as /hexide-bd-lite" |
| 3 | 07:42:29 | "Have some explore agents review sc-runtime upgrade and I would like you to evaluate migrating entirely to sc-runtime scaffolding" |
| 4 | 07:46:47 | "I think you are underestimating the move.  I am taking moving to full sc-runtime tokio app" |
| 5 | 07:51:43 | "I would generate scaffolding, the bd backend is shared with btit (is that correct)? / I would also like to revisit the cli and normalize it with bd as much as possible.  We will need to support bd create and a few other commands." |
| 6 | 07:59:16 | (answers to intake round 2) "A) shared crate on crates.io / We should use Monty-invoke to call bd (fast) if possible / 1. Yes / 2. Yes / 3. Yes / 4. Your initial list is a good start / 5. No, bd is too slow.  We become source of truth locally / 6. Error for mvp / 7. Upgrade to 1.4.2 (released today)" |
| 7 | 08:02:38 | "Http was released in 1.4? / We can implement both backends against same trait.  (Since bd cli already working) / So we can post http directly?  No cli to spin up?" |
| 8 | 08:08:21 | "Do we could implement the same http Openapi interface?" |
| 9 | 08:12:46 | "Send upstream request to pyr@run (architect of sc-runtime) now" |
| 10 | 08:14:00 | (pasted ATM from pyr@run with the answers; see section 2) |
| 11 | 08:18:35 | "Why would we need to run bd serve? / Repeat questions w/ recommendations" |
| 12 | 08:35:07 | (answers to the 23 questions) "Cli is mvp (works today) http would only be yo remote bd server.  Cache allows us to work if server vpn drops or WiFi flakey.  I do not see a lot of edits occurring on both sides of a subset of bd.  (bdc only works on filtered list + bd blocking, not entire store). / 1-15 yes / 16-17 conflicts keep both copies (don't throw away conflict).  We will want to set up hook to fire on conflict to notify agent to resolve conflict.  (Monty hook send atm message.  This is example in sc-runtime) / 18. One daemon per bd/dolt server (multiple dolt databases) / 19. I don't think bd hooks are used any longer. / 20. Don't worry about current schema (migration).  Current schema is reference only.  I would match bd schema. / 21. Yes / 22 y / 23. Size estimate when design finalized" |
| 13 | 08:44:16 | (answers to round 5) "1. btit tomorrow / 2. Don't shared crates already exist? / 3. Look at how bd does this (same design) / 4. Dolt has conflict resolution.  bd server is backed by dolt. / 5. Do we want to merge phase-d first or abandon? / Note: don't worry about pour, I already rewrote an improved pour vs. bd primitive pour in sc-compose we will use this post mvp." |
| 14 | 08:52:43 | "So we will need 30-50 bdc per computer?" |
| 15 | 08:59:54 | "Abandon phase-d / Does path-per-db match bd openapi? / Dolt conflict - yes / keeping the crate names sc-beads and sc-bd-cli. - yes / I think we should split sc-beads into cli and http crates (2 implementations of same trait) / Question:  is bd openapi similar/same as https://github.com/gastownhall/bdp/blob/main/specs/generated/openapi/core.openapi.json" |
| 16 | 09:05:59 | "1. sc-bd-http & sc-bd-cli / 2. Defer" (1 = name of the HTTP crate; 2 = defer BDP) |
| 17 | 09:25:55 | "1. I would remove and rewrite records.  Use req-authoring agent in new judge-jev (pr ci running now).  All records raptor compliant (from integrate/judge-jev branch of raptor). / Note: for records to pass 'judge-jev quality' writing with req-authoring based on sc-compose template is much faster than trying to edit them.  (5 min vs hours + lost context). / Make sure plan is written before starting records)" |
| 18 | 18:31:03 | "are records created raptor/judge-jev quality approved?" |
| 19 | 18:36:30 | "decisions: / d-1 - if claim succeeds offline, we move on.  bd ready is a calculated number, not saved to db. / d-2 - (a) conflict / d-3 - btit will use same crates/ape we create.  if we support both sync/async in beads trait/calls, these should be feature flagged consistent w/ sc-runtime feature flags.  I expect both bdc and btit to use async (tokio) calls. / d-4 - hmm, I think one per database would offer best write performance.  I do not expect a lot of writes to be occurring.  thoughts?  we may be supporting 30-50 remote dolt db (single server), however generally no more than 5-10 are active over any 1-hour timeline / d-5 4 waves is acceptable 1-4.  what is wave-0?  scratch work done before we start?" |
| 20 | 18:40–18:46 | (four pasted ATM messages from bc-lead; see section 2) |
| 21 | 19:27:56 | "can you display intent.md content?" |
| 22 | 19:28:20 | "d-6 what is no-ATM rule?" |
| 23 | 19:30:34 | "you recorded my words as intent.md?  I expect my words are used for anchors.  my words in anchor -> produces -> anchor statement that plan is verified against. / intent.md describes the work planned for the phase and includes strategic information to keep team aligned and making decisions aligned w/ intent (what we planned)" |
| 24 | 19:31:05 | "intent is important context for agents working on this phase.  i.e. as important as claude.md is for the repo" |
| 25 | 19:39:05 | "one piece of information that is important in intent is that current design is 'reference only' and is to be used for working implementations and test of specific modules, NOT something we are refactoring.  It is important that zero architectural intertial from current code in crates influance architect of what we are building. / anchors are acceptable" |
| 26 | 19:39:35 | "do you have sprint bd written following /hexide-bd-planning ?" |
| 27 | 19:40:39 | "is bcs writing records based on the req/adr you proposed?" |
| 28 | 19:40:46 | "lock anc-020" |
| 29 | 19:42:27 | "I want you coordinating the planning so we can start the phase.  there is a lot of work to do.  I don't want draft records sitting around.  I want ALL records created following the process I outlined to bcs." |
| 30 | 19:42:49 | "I would like you to send batches of 5-8 records per bead to bsc" |
| — | 19:44:53 | **Context compaction.** |
| 31 | 19:45:24 + 19:45:32 | "make sure bcs is told to use sc-compose raptor templates to create raptor compliant templates (raptor integration/judge-jev branch) AND I want bcs to use @"req-author (agent)" agent to create `judge-jev quality` passing records based on the requirement details you supply.  <-- I expect this (after you verify it is written correctly) information to be sent to bcs for EVERY record requirement.  If bcs struggles for more than 5 minutes on any record, he stops and continues with the rest.  He will report 'why' <-- returned from judge-jev quality the" … "record does not pass in his report to you." |
| 32 | 19:46:45 | "I want every bead to contain the preliminary direction so bcs reads the important strategy every bead.  when he compacts the 'easy way' will be lost and if he starts trying to brute force this, he will takes hours per record.  this is why I added the 5-minute cutoff." |
| 33 | 19:47:13 | "I did NOT tell you to run req-author.  I told you to delegate this to bcs" |
| 34 | 19:47:31 | "ONLY on records bcs has" (in reply to bcs: "hold remains in force") |
| 35 | 19:47:54 | " has trouble with do you run req-author w/ fresh info.  do not try to get badly written record to pass." |
| 36 | 19:48:46 | "ok, Now I want a /hexide-bd-planning beads written.  you follow @.atm-bd/hexide-bd-lite/roles/hexide-bd-architect.md standards" |
| 37 | 19:49:30 | "you can split off scratch work w/ bct/bcl/background agents where necessary." |
| 38 | 19:50:13 | "if there are working scratch examples which are correct, commit/push and reference them in plan to merge or cherry-pick" |
| 39 | 19:50:32 | "what sc-compose version are you using?" |
| 40 | 19:50:48 | "must be 1.9 of sc-compose" |
| 41 | 19:51:35 | "report this to arch-comp@sc-compose and arch-hex@hexide-bd" (the sc-compose 1.9 TOML-escape bug in the hexide-plan pour) |
| 42 | 19:52:21 | "how to proceed on getting all details of plan written?" |
| 43 | 19:53:06 | "can you pour now?" |
| 44 | 19:53:20 | "I don't know why you write markdown when you can simply write beads" |
| 45 | 21:55:24 | "you have not been planning?" |
| 46 | 21:55:43 | "then you have likely lost all context of the project" |
| 47 | 21:56:08 | "I specifically had you route records to bcs at a point you had ideal context to build the plan" |
| 48 | 21:57:09 | "how do we recover important context from out discussion?" |

The compaction summary also lists all user messages up to 19:42. Its quotations match the words above.

---

## 2. Decisions and rulings

### 2.1 Owner decisions

Each entry gives the question as the architect put it, the owner's verbatim answer, and the rationale given.

**Intake answers (07:46–09:26)**

- **Full regeneration.** Owner, 07:46: "I am taking moving to full sc-runtime tokio app". Owner, 07:51: "I would generate scaffolding". Rationale: the architect's upgrade-in-place framing was "underestimating the move".
- **Shared backend crate.** Owner, 07:59: "A) shared crate on crates.io". Option A, as the architect put it: "Make the backend a shared, async crate that both btit and beads-cache depend on."
- **Monty for bd calls.** Owner, 07:59: "We should use Monty-invoke to call bd (fast) if possible". The architect rejected this; see section 4.
- **Round 2, items 1–3.** "1. Yes 2. Yes 3. Yes". These accepted:
  1. generating a fresh scaffold;
  2. the shared crate (option A);
  3. the CLI mirroring bd's verbs, with cache-only commands under `bdc cache …`.

  Item 3 was later superseded by "bd connect to us".
- **Round 2, item 4: verbs for v1.** "4. Your initial list is a good start".
- **Round 2, item 5: writes always go through bd.** Owner rejected it: "5. No, bd is too slow.  We become source of truth locally".
- **Round 2, item 6: unsupported verbs.** "6. Error for mvp".
- **Round 2, item 7: output fidelity against bd 1.3.x.** Owner changed the version: "7. Upgrade to 1.4.2 (released today)".
- **Both backends behind one trait.** Owner, 08:02: "We can implement both backends against same trait.  (Since bd cli already working)".
- **Serve bd's OpenAPI.** Owner, 08:08: "Do we could implement the same http Openapi interface?" The architect turned this into: the daemon serves bd's `/v0`, and stock `bd connect` is its client.
- **Upstream to sc-runtime.** Owner, 08:12: "Send upstream request to pyr@run (architect of sc-runtime) now".
- **bd serve.** Owner, 08:18: "Why would we need to run bd serve?" This led to rejecting supervision; see section 4.
- **The 23-question block** (08:35). The owner answered the numbered list the architect gave at 08:18:
  - "1-15 yes". This accepted:
    - 1: the goal;
    - 2: fresh scaffold with the old crates as reference;
    - 3: phase D as reference only;
    - 4: pin bd 1.4.2 with the contract corpus;
    - 5: serve `/v0`;
    - 6: the MVP operations;
    - 7: `bdc` = `bdc cache …` plus `bdc daemon`;
    - 8: Python as a thin `/v0` client;
    - 9: MCP in the last wave;
    - 10: the shared crate;
    - 11: CLI by default, HTTP only when configured, never supervise `bd serve`;
    - 12: Monty only for scripted jobs and hooks;
    - 13: the btit architect (answered later);
    - 14: local commit plus outbox, retried until accepted;
    - 15: local bd-hash IDs, never remapped.
  - "16-17 conflicts keep both copies (don't throw away conflict)." This overrode the architect's proposals 16 ("bd wins") and 17 ("rolled back to bd's state").
  - "We will want to set up hook to fire on conflict to notify agent to resolve conflict.  (Monty hook send atm message.  This is example in sc-runtime)"
  - "18. One daemon per bd/dolt server (multiple dolt databases)". This changed the architect's "one daemon per bd workspace per machine".
  - "19. I don't think bd hooks are used any longer."
  - "20. Don't worry about current schema (migration).  Current schema is reference only.  I would match bd schema." This overrode the architect's proposed BD-CACHE v3 migration.
  - "21. Yes": upstream first.
  - "22 y": `integrate/phase-e` cut from develop, lite mode.
  - "23. Size estimate when design finalized". This replaced the proposed "≥30% cut".
  - Rationale given in the same message: "Cli is mvp (works today) http would only be yo remote bd server.  Cache allows us to work if server vpn drops or WiFi flakey.  I do not see a lot of edits occurring on both sides of a subset of bd.  (bdc only works on filtered list + bd blocking, not entire store)."
- **Round 5** (08:44):
  - "1. btit tomorrow" (Q13, the btit architect).
  - "3. Look at how bd does this (same design)" (several databases).
  - "4. Dolt has conflict resolution.  bd server is backed by dolt." (conflict model)
  - "Note: don't worry about pour, I already rewrote an improved pour vs. bd primitive pour in sc-compose we will use this post mvp."
- **Abandon phase D.** Owner, 08:59: "Abandon phase-d". Rationale (the architect's recommendation, accepted): merging 43k lines that would be rewritten at once puts a 0.5 scaffold on develop that doesn't match the design, and adds review and CI cost for code with no future.
- **Conflict model.** Owner, 08:59: "Dolt conflict - yes". That means base/ours/theirs, resolved by `--ours`, `--theirs` or a merged row.
- **Crate names and split.** Owner, 08:59: "keeping the crate names sc-beads and sc-bd-cli. - yes"; "I think we should split sc-beads into cli and http crates (2 implementations of same trait)". Owner, 09:05: "1. sc-bd-http & sc-bd-cli".
- **BDP.** Owner, 09:05: "2. Defer".
- **Records process.** Owner, 09:25:
  - "I would remove and rewrite records.  Use req-authoring agent in new judge-jev … All records raptor compliant (from integrate/judge-jev branch of raptor)."
  - "Make sure plan is written before starting records".
  - Rationale: "writing with req-authoring based on sc-compose template is much faster than trying to edit them.  (5 min vs hours + lost context)."

**Plan decisions** (owner, 18:36). The architect's options were posed at 09:30 in `<decision>|<recommended>|<options>` form.

- **D-1, claims while offline.** Recommended (a): local, then conflict. Owner: "if claim succeeds offline, we move on.  bd ready is a calculated number, not saved to db."
- **D-2, a locally minted ID that collides in bd.** Owner: "(a) conflict".
- **D-3, btit's sync trait, `dolt.rs` and `locks.rs`.** Owner: "btit will use same crates/ape we create.  if we support both sync/async in beads trait/calls, these should be feature flagged consistent w/ sc-runtime feature flags.  I expect both bdc and btit to use async (tokio) calls."
- **D-4, SQLite files.** Owner: "hmm, I think one per database would offer best write performance.  I do not expect a lot of writes to be occurring.  thoughts?  we may be supporting 30-50 remote dolt db (single server), however generally no more than 5-10 are active over any 1-hour timeline".
  - The architect agreed and added: "open each file on first use and close it after an idle period, say 1 hour … Do you agree with closing idle files after an hour?"
  - **The owner never confirmed the idle close** (decision bead bdc-phase-e.1).
- **D-5, phase shape.** Owner: "4 waves is acceptable 1-4.  what is wave-0?  scratch work done before we start?"
  - The architect answered that wave 0 is optional build work alongside planning, and recommended not using it.
  - Later, owner 19:49: "you can split off scratch work w/ bct/bcl/background agents where necessary."
- **D-6, keep ADR-BDC-0010 (no-ATM rule).** Owner, 19:28: "d-6 what is no-ATM rule?" The architect explained it and recommended (a), keep.
  - **The owner gave no explicit decision.** Decision bead bdc-phase-e.2 is still open.
  - The records were written to recommendation (a) anyway: ADR-BDC-1107 carries the rule forward.
- **D-7, a `/v0` write that creates or moves an issue outside every scope and blocker closure.**
  - Filed at 20:18 as bdc-phase-e.16. Recommended (a): a bead with a pending outbox entry or an open conflict counts as a member until confirmed.
  - The other options were (b) 422 rejection and (c) drop the local row once delivered.
  - **No owner answer yet.** REQ-BDC-1111 is held.
- **Q13, the btit architect.** Owner: "btit tomorrow". Still open (bdc-phase-e.3). The btit review of REQ-1115–1117 and ADR-1106 was planned for 2026-12-23.

**Anchors**

- Owner, 19:30: "my words in anchor -> produces -> anchor statement that plan is verified against". The anchors moved to `anchors.json`.
- Owner, 19:39: "anchors are acceptable". ANC-001..019 were locked.
- Owner, 19:40: "lock anc-020".

**Process directives after compaction**

- Owner, 19:45: 5–8 records per bead; the req-author agent; Raptor `integration/judge-jev`; a 5-minute cutoff; report judge-jev's "why".
- Owner, 19:46: the direction goes into every bead.
- Owner, 19:47: "I did NOT tell you to run req-author." Then "ONLY on records bcs has", meaning bc-lead's hold covers only PR #144.
- Owner, 19:47: "do not try to get badly written record to pass".
- Owner, 19:50: "must be 1.9 of sc-compose".
- Owner, 19:53: "I don't know why you write markdown when you can simply write beads".

### 2.2 bc-lead rulings and review (phase lead)

- **01MAFGV9MEZS61QKMQK4H992RG** (18:40), review notes:
  1. "plan/phase-e sits on 5c44ae3 = integrate/phase-d head … rebase the plan onto develop c4513c3"
  2. "CI blocker: scripts/lint_no_atm.py (ADR-BDC-0010) scans docs/ … Either word them generically … or the phase records retire ADR-BDC-0010 explicitly"
  3. "the plan advertises config.get and routes /config/{key}, but the MVP list in ANC-E06 does not include it. Add it to the anchor (owner words) or drop the route." The route was dropped.
  4. Record ids must not collide with REQ-BDC-1001..1005. Ruled: new ids start at 1101, and the old records are removed in the same PR.
  5. Hexide step-2 artifacts were missing (plan.toml, `.atm-bd/phase-e.toml`, `.sc/hexide/context.md`, integrate/phase-e, stack ledger).
  6. "Q13 … and D-4 idle-close … file them as phase decision beads."
  7. "bcs is drafting 5 records via req-author … as a head start".
- **01MAFGY2Z417CYTH7X6ZWP3T4D** (18:41): "Force-adding .sc/hexide/context.md matches how .sc/judge-jev and .sc/plan-anchor are tracked — go ahead. bcs is told: ids from 1101, generic notify wording, draft PR only, held until plan approval."
- **01MAFH15Z2F0W724GKXYT35A72** (18:43), gap raised by bcs: "per-issue outbox order lets a DepAdd keyed on issue A push before the Create of B that it references … Suggest: a write that references another locally created, still-pending issue waits behind that issue's Create (or Refused 'not_found' on a pending local id is treated as Unavailable)."
  - Architect ruling: add the `cache_outbox_after` table.
  - "Rejected: reinterpreting not_found as Unavailable, because it would hide real refusals."
- **01MAFH6AHR5QAF1P5X05XN5MTW** (18:46): "I ruled for bcs on REQ-BDC-1105: E13 'retry until accepted' applies to unavailable writes; refused/precondition writes are kept per ANC-E16 and §3.3, not retried." The architect tightened the anchor statement to match.
- **01MAFMK7TXNM4WR83M7AJMTRJE** (about 19:45, relayed by bcs): "hold batches bdc-phase-e.4.x and legacy removal". The owner limited it: "ONLY on records bcs has".

### 2.3 pyr@run (sc-runtime architect)

**01MAED103SH936FTN9TWYFT14Q** (08:14). Checked against sc-runtime develop and the pinned router (axum 0.8.9, matchit 0.8.4):

> 1) {id}:verb — NOT supported by the pinned matchit. Inserting /v0/beads/issues/{id}:claim fails with InvalidParamSegment (axum panics on it), and /issues/ab-1:claim matches /issues/{id} with id='ab-1:claim'. Literal collection verbs (/v0/beads/issues:query, :count, :batchGet, ready:count) DO route as plain literals. Seam: register one /v0/beads/issues/{id} per method and split the param on the last ':' in your handler (no ':' = plain issue op; unknown verb = bd's 404). No runtime change needed; I would not add a rewrite layer.
>
> 2) bd bodies — SUPPORTED, with three caveats. … (a) a project 4xx whose Content-Type is NOT application/json is rewritten into an Envelope (invalid_input_envelopes), so always send bd's 4xx as JSON; (b) the runtime's own rejections stay Envelope: request timeout (RUNTIME.REQUEST_TIMEOUT), drain timeout, and Host rejection; (c) unknown paths get axum's default 404.
>
> 3) Paths — no clash. Reserved paths are only /health, /openapi.json, /metrics, and /mcp when MCP is mounted; /healthz and /v0/beads/context are free. The Host check is off unless allowed_hosts is configured; if you configure it, list 127.0.0.1 and localhost (with no port they accept any port).
>
> 4) OpenAPI — mixing is NOT supported: /openapi.json is the utoipa document only … Register bd routes with OpenApiRouter::route (undocumented, kept out of the generated spec) and serve the pinned bd spec yourself at its own path (e.g. /v0/openapi.yaml).
>
> 5) Streaming — PARTIAL. … only Content-Type text/event-stream bodies are ended (end_streams_on_drain). …
>
> 6) Typed ops + foreign routes — SUPPORTED: both are routes on the same OpenApiRouter in one daemon.
>
> Supervised long-lived child: not in sc-invoke's scope today (sc-invoke runs bounded per-call invocations). Keep it local for now; send me the shape you need and I'll weigh it as a runtime extension point for the next release.

The architect replied (01MAED182AJX7S9752Y4MGAQG3) that bd's `events:watch` is `text/event-stream`, so item 5 is covered, and that pyr's seams for items 1, 2 and 4 are accepted.

**01MAFNH574068BB4D435QP3KQ7** (20:01): "all three accepted and filed."

- "1) run-eztf (P1): yes, these get redesigned onto injected clocks, fake processes and explicit signals. Our own rule forbids timing-dependent tests too. … Skipping by name is fine until then."
- "2) run-fmph: … new_project.py always runs setup/lint/test/build-cli/build-daemon with no way to opt out; we'll add a generate-only flag."
- "3) run-l5es: a no-example option that keeps the schema/membership/snapshot machinery green with no example domain."
- "All three are planned for the next sc-runtime release".

### 2.4 arch-comp@sc-compose and arch-hex@hexide-bd

- **arch-comp** (m133, about 19:55): "Confirmed. This is an sc-compose bug, not a template mistake. sc-compose owns the fix: GitHub #1290, bead comp-05myq."
  - "when sc-compose bead renders TOML, it escapes the output of {% set x %}...{% endset %} blocks and macros a second time. '| safe' does not help."
  - "I reproduced it on 1.9.0 and on our 1.10.0 build, so upgrading to 1.10.0 will not fix it."
  - "Workaround: write the block's lines out at each place they are used."
  - "arch-bdc: please take the corrected template from hexide-bd rather than editing your installed copy."
  - "'not found in search paths' is bd's own message, so changing it belongs in bd."
- **arch-hex** (01MAFN4F6T74ZZX488FBQGJ7DQ): "Confirmed: in TOML formula mode sc-compose escapes {% set %} captures, and | safe is ignored there. Filed randlee/sc-compose#1290 … hexide fix: PR randlee/hexide-bd#401 writes [steps.metadata] out per step (bead hxd-phase-j.11). It ships in the next hexide release; until then, your hand-made steps are fine."

### 2.5 Architect rulings, made under the role, during record writing (to bcs and bct)

- **E0.1 template tests** (decision bead bdc-phase-e.15):
  - Generate without `just test`.
  - The bounded-queue saturation test may run if it neither spins nor sleeps.
  - `--skip` the process, timer and flush tests; never edit the template tests.
  - Report the tests upstream.
- **E0.1 prototype accepted.** Commits b971dac (generated) and 7b7bb6c (widget removal and bd pin) on `scratch/phase-e-wave-1-scaffold`, base e5fa06f. Rulings:
  - removing the widget-only pairing/membership framework is accepted;
  - keep the `schema` crate (E1.1 owns it);
  - rename the binary to `bdc`;
  - `widgets.db` becomes a data directory;
  - narrow the skips to exact names;
  - vendor `openapi.v0.yaml`.
- **The definition of a `/v0` write** (20:58): "a request to one of the write operations REQ-BDC-1106 lists … that the daemon accepts after its project check and local validation. A request answered with 400, 404 or 409 is not a write: it commits nothing and enqueues nothing."
- **New `resolved` outbox state** (20:25): resolving moves the entry to `resolved` and keeps the payload. Later writes use theirs' revision as `expected_version`. This produced the new record REQ-BDC-1122.
- **REQ-BDC-1121**, after-edges, was split out (20:21).
- **REQ-BDC-1113 narrowed.** "a conflict hook that fails or times out does not stop outbox delivery". The logging duty was dropped.
- **NFR-BDC-1102** (crash): acked writes are kept with their outbox state, and refused or conflict entries are not resent.
- **`--json` has one shared definition**: "The bd CLI flag that requests JSON output."
- **ADR-BDC-1107 alternatives.** Four were rejected:
  - a built-in messaging call;
  - a compiled-in plugin per messaging system;
  - no notification;
  - reusing bd's hooks.

---

## 3. Technical facts established, with evidence

### 3.1 sc-runtime

Sources: the upgrade survey via `gh api`, and the template agent reading the v0.7.0 clone at commit **23f4e0c**.

**Versions**
- Latest release is v0.7.0 (2026-12-22). beads-cache was pinned to v0.1.0.
- Releases since: v0.1.1, 0.2.0, 0.3.0, 0.4.0, 0.5.0, 0.5.1, 0.5.2, 0.6.0, 0.7.0.
- `main` is 0.7.1, unreleased.
- One shared version for every crate; mixed versions are unsupported (v0.6.0 notes).

**Crates**
- sc-config, sc-config-py, sc-transport, sc-command, sc-runtime;
- sc-runtime-desktop (new in 0.7);
- sc-storage, sc-runtime-db-sqlite, sc-runtime-db-sqlx;
- sc-invoke, monty-invoke, sc-cron, sc-record-attr.
- `sc-cron-commands` was removed in 0.5.0.

**Breaking changes**
- **0.4:** sc-command `OpError`; `RuntimeError` becomes a struct; sqlite re-exports `rusqlite::types::Value`.
- **0.5:** sc-cron rebuilt as `Cron<S>` with table `sc_cron_schedules`, and no migration from 0.4. The `blocking` feature is renamed `sync`.
- **0.6:** sc-cron moves to `jiff`; croner 5 requires a seconds field; `OpError.details` becomes `Option<Box<Value>>`; `preserve_order`.
- **0.7:** typed operation registration shared across HTTP, MCP and CLI.

**Pins**
- `rusqlite = "0.43"` with bundled, hooks and cache (`crates/sc-runtime-db-sqlite/Cargo.toml`); libsqlite3-sys 0.40.0.
- beads-cache was on rusqlite **0.41**, not 0.39. Adopting the scaffold forces 0.43.
- tokio 1.54.1; MSRV 1.98.1, edition 2024.

**Template variables** (`template/cargo-generate.toml`)
- `db` (default `sqlite`), `mcp` (default true), `cron` (default false), `licence`, `ui` (`none|web|web-desktop`), `mcp_app`, `port`.
- There is **no `desktop` variable**.
- `cron` is a prompt only, with no conditional block; the code is kept behind cargo `#[cfg(feature = "cron")]`.
- Wizard fixtures have no `ui` key.

**Generated crates**
- api-types, service, daemon (`ops.rs`, `composition.rs`, `routes.rs`, `mcp.rs`, `cron.rs`, `observability.rs`), cli, schema, store-sqlite, the store adaptors, and desktop.

**Operation declaration and registration**
- `api-types/src/lib.rs:22`: `pub const WIDGET_CREATE: sc_command::OpName = sc_command::OpName::new("widget.create").unwrap();`
- `daemon/src/ops.rs:92`: `ops.add(api_types::WIDGET_CREATE, surfaces(), bind!(stores, async |store: Stores, request| {...}))`
- `Surfaces{http,mcp}` (sc-command `ops.rs:29`); `Built<S>{http: OpenApiRouter, tools: ToolRouter<S>}` (l.57); `add<Req,Resp,H,Fut>` (l.113-123); `build()` fails on a duplicate name (l.181).

**Builder** (`crates/sc-runtime/src/builder.rs`)
- `builder(app,&DaemonConfig)` l.93; `.stores(F)` l.166; `.routes(FnOnce(S)->OpenApiRouter)` l.188 ("mounted as given", l.182-192); `.mcp(...)` l.209; `run()` l.253; `run_with_cleanup_and_bound` l.296.

**Router** (`router.rs`)
- `with_runtime_routes` l.251; reserved paths l.616: `/health`, `/openapi.json`, `/metrics`, `/mcp`.
- `end_streams_on_drain` l.354 (text/event-stream only); `invalid_input_envelopes` l.372.

**sc-storage**
- `StorageRow` (`lib.rs:11`).
- Async `Reader`/`Writer`/`Tx`/`Transactional` (`async/mod.rs`, `#[async_trait]`). The transaction producer may be replayed (l.31-33).
- `sync/mod.rs` holds the blocking variants.

**sc-runtime-db-sqlite**
- `SharedDb::new(path, observability, SharedReadPoolConfig)` (`shared_db_reader_lanes.rs:58`): one writer thread plus reader lanes.
- `apply_schema` (`shared_db.rs:33`); `Transactional` with at most 5 attempts (`ports/body.rs:112,160,193`).
- `read_snapshot_async` (`snapshot_read.rs:84`) takes the sync `SqlReader`.
- Migrations: `sqlx::migrate!("./migrations")` (`store-sqlite/src/lib.rs:123`).

**sc-cron**
- `Cron<S>`: `new` l.227, `add` l.255, `trigger` l.342, `run(cancel)` l.440.
- `NewSchedule{name,cron,job,input}` l.80; `CronApp` trait l.165; dispatch l.351-358.
- Template: `pub type Scheduler = Cron<SharedDb>` (`daemon/src/cron.rs:125`). It registers ProcessInvoker, PythonInvoker and MontyInvoker.

**sc-invoke and monty-invoke**
- `Invoker` trait (`sc-invoke/src/invoker.rs:6`); `Job{kind,spec,timeout}`, `Env`, `Output` (`lib.rs:39-45`).
- Monty: `HostCtx` l.17, `HostFn` l.22, `with_host_fn` l.46 (`input` is reserved); the spec is `{"source": "..."}`.

**The Monty ATM example**
- `template/examples/monty/cron.py:29-32` only calls `atm_run("agent", ["list"])`. It does **not send a message**.
- `docs/sc-cron/monty-generated-example.md:11-16` shows `MontyHostRegistry … with_atm(AtmHostConfig::default())` and `scheduler.with_monty_hosts`. **No Rust at v0.7.0 implements this.**

**Config and observability**
- `sc_config::load` (`load.rs:95`); `Layers` (`layers.rs` l.133/139/187).
- The template loads `config/default.json`, then `local.json`, then the env (`composition.rs:270-274`).
- `sc_observability::v2::LoggerBuilder` (`observability.rs:83`).

**Measured from the bct prototype** (20:00)
- The generated tree is about 10k lines with the widget example. Removing the widget is about 3.5k lines of deletion.
- What remains is about 5.3k Rust lines, about 2,490 of them production. E0.1 has a budget of 2,800.
- `just new` has no skip option.
- The generated binary is `beads-cache`; the config default is `widgets.db`.
- A filtered test run passed 19 with 50 filtered. The exact `--skip` list is in bct message 01MAFNF0PSNN8THKCV1Z1SEFEA.

### 3.2 bd 1.4.2

Source: the clone at scratchpad `beads-v1.4.2`. "spec" means `internal/httpapi/spec/openapi.v0.yaml`.

**Release history**
- `bd serve` existed before 1.4. The 1.2.1 notes add bearer auth and `brief` fields.
- `bd connect` arrived in 1.4.0-rc.1, marked EXPERIMENTAL. The 1.4.1 and 1.4.2 fixes are all client-side.
- bd hooks do not fire for HTTP writes.

**The spec**
- Version 0.1.0: **46 operations, 102 schemas**.
- No `servers` entry. "the wire contract version is the `/v0` path prefix".

**Schema v74**
- MySQL/Dolt migrations live in `internal/storage/schema/migrations/`; `LatestVersion()` is at `schema.go:246`.
- `issues` is created in 0001. Columns added later:
  - `started_at` (0027);
  - `is_blocked` (0046, a materialized flag);
  - `storage_class` (0060);
  - `current_revision BIGINT NOT NULL DEFAULT 1` (0067, the source of the wire `revision`);
  - `attribution_status` (0068), `participation_generation` (0070), `removed_restriction` (0071), `arrival_seq` (0073).
- `dependencies` (0002). 0041/0043 replaced `depends_on_id` with `depends_on_issue_id`, `depends_on_wisp_id` and `depends_on_external`; 0050 added a deterministic id and unique keys.
- Other tables:
  - labels (0003), comments (0004), events (0005);
  - `bd_events_journal` (0064; 0066 adds `actor`);
  - config and metadata (0006/0007);
  - `child_counters` (0008), `leases` (0055);
  - `issue_versions` and `store_epoch` (0067);
  - `epoch_minted_addresses` (0072), `id_tombstones` (0074);
  - the `ready_issues` and `blocked_issues` views;
  - `wisp*` twins.

**ID generation**
- `internal/idgen/hash.go:55` hashes `sha256("%s|%s|%s|%d|%d", title, description, creator, timestamp.UnixNano(), nonce)`, then base36. Bytes by length: 3→2, 4→3, 5→4, 6→4, 7→5, 8→5.
- `mintTopLevelID` (`internal/storage/domain/issue.go:1731-1779`):
  - config `issue_id_mode == "counter"` gives `prefix-N`;
  - otherwise `ComputeAdaptiveLength` (`adaptive.go:25`) picks the smallest L in [3,8] with `1-exp(-n²/(2·36^L)) ≤ 0.25`;
  - it tries nonces 0–9 per length, checking `Taken()`.
- Child ids come from `child_counter.go:26-76`: max(counter, highest existing or retired child) + 1. See also `types.GenerateChildID` (`id_generator.go:48`).
- The prefix comes from config `issue_prefix`, which `bd connect` reads at `cmd/bd/connect.go:419`.

**MVP operations** (spec line numbers)
- Reads: healthz :346, context :362, ready :386, blocked :695, issues :1131, issues:query :2381, issues/{id} :3008 (`revision` at :8479), dependencies :6133.
- Writes: POST issues :2174 (`CreateIssueRequest` :13714), PATCH :3092, :close :4055, :reopen :4284, comments :3518 (append-only, so no conflict code, :3591), dependencies:add :6564.
- Agent operations: :claim :3651, :release :3714, :heartbeat :3955.
- `ContextResponse` required fields (:9116): `api_version`, `bd_version`, `schema_version`, `backend`, `dolt_mode`, `database`, `project_id`, `capabilities[]`, `wire_revision`, `min_client_wire_revision`.
- Problem body (:14025) is `application/problem+json`.
  - Required: `status`, `title`, `code`, `request_id`.
  - Optional: `reason`, `param`, `expected_version`/`actual_version` and others.
  - Code vocabulary at :14049.
- Rules for every route (:46-160):
  - an unknown query parameter gets 400 `unknown_parameter`;
  - a non-JSON body gets 400;
  - the Host allowlist applies;
  - a `Bd-Project-Id` mismatch gets 400 `project_mismatch`;
  - a `Bd-Wire-Revision` below the floor gets 400.

**Capabilities and handshake**
- `routes.go:1237` `Capabilities()`; `behaviorCapabilities` at :1218; `CurrentWireRevision=2` and `MinClientWireRevision=0` (`wire_revision.go:24/30`).
- Client token table (`internal/httpclient/wire/handshake.go:52-123`): `ready.list`, `blocked.list`, `issues.list`, `issues.query`, `issues.get`, `issues.create`, `issues.update`, `issues.close`, `issues.reopen`, `issues.addComment`, `dependencies.list`, `dependencies.add`, `issues.claim`, `issues.release`, `issues.heartbeat` (plus `config.get`, which was dropped).
- Handshake checks (`handshake.go:615-672`):
  1. `api_version=="v0"`;
  2. `checkWireRevision` (:476) fails if either revision is above 2;
  3. `project_id` equals the pin.
- `bd connect` (`connect.go:284-307`) pins `project_id`. It then reads `GET /config/issue_prefix`, and on failure only prints a note (:419-433).
- Baseline operations, not preflighted: health, context, ready, issues.list, issues.get (:37-43).
- Others run `Preflight` (:700), giving `CapabilityError` (:741). Claim is deliberately not baseline.
- The only behavior token the client checks is `issues.batchApplyLarge` (`writes.go:523`).

**Mount root**
- `internal/httpclient/wire/client.go:214`: the `bd connect` URL is a "mount root". Requests use `base.JoinPath(path)` (:446). Only a query or fragment is refused.
- The `Bd-Project-Id` header is sent once pinned (`client.go:21-29`).
- This is what makes `/db/<name>` mounts work.

**Optimistic concurrency**
- `revision` is a decimal string, compared for equality only (:8479), backed by `issues.current_revision`.
- `expected_version` is accepted on PATCH (:3161), :close (:4122), :reopen (:4328), delete and batchApply.
- A miss gets 409 `precondition_failed` with `actual_version`. A JSON number instead of a string gets 400.
- There is no ETag or If-Match.
- `:casMetadata` is at :4411. Heartbeat is fenced by the lease (:3987).

**Contract corpus**
- `.github/workflows/release.yml:215-218` builds `beads_<ver>_contract_corpus.tar.gz` from `cmd/bd/protocol/testdata/corpus`.
- 35 files: `manifest.json` plus 17 flat and 17 envelope.
- It is **CLI `--json` output, not HTTP** (`cmd/bd/protocol/corpus.go:1-60, 242`).
- The HTTP conformance suite is the separate `internal/httpclient` served tests.

**Multiple databases**
- One `bd serve` serves one project. `Bd-Project-Id` guards against reaching the wrong server; it does not route.

**Host state**
- This host has bd 1.3.4, not 1.4.2. Upgrading was raised with the owner at 20:01 and not answered.

### 3.3 btit and sc-beads

- btit (randlee/beads-task-issue-tracker) keeps its traits inside `src-tauri/` and publishes no crates.
- `sc-beads` is a verbatim copy of btit's `BeadsBackend`, `CliBackend`, `DoltOperations` and `CloseSuggestions`, taken at btit commit **8d8e82ae9f85**. It stays at edition 2021 to keep the copy exact (`crates/sc-beads/Cargo.toml:5`).
- `sc-beads` and `sc-bd-cli` were **never published** to crates.io, despite the 0.1.0 notes.
- `BeadsBackend` (`crates/sc-beads/src/backend.rs:31`) and `CacheBackend` (`crates/sc-beads/src/cache.rs:1047`) are both **synchronous**.
- `Fingerprint` is at `sc-beads/src/cache.rs:421`, built at `sc-bd-cli/src/cache.rs:292`.
- **Blocker closure does not exist today.** The cache keeps only bd's blocked and ready answers, cut to scope members (crate survey).
- Scope filtering: `crates/bd-cache-model/src/scope.rs`. `backend()` (l.463) drops `status`; `holds`/`admits_status`/`selects` (l.492-581); `ALL_STATUSES`; `IDS_PER_CALL = 100`.
- Sync: `crates/bd-cache/src/sync.rs`. The fingerprint is `bd version` plus the sha256 of `bd schema`. The cursor is `last_ok_at - 2min`.
- `ready.rs` rules (694 lines) cover close, reopen, dep_add and parent-child propagation, erring toward "not ready".
- BdCli error classification: `cache.rs` `check_exit` (~l.80-110); `BdCli::run` (l.125-195); `time_left` (l.115).
- `bd close` has no `--if-*` flags, so a guarded close is two calls.

### 3.4 BDP

Comparing `gastownhall/bdp` Core 0.2.3 `specs/generated/openapi/core.openapi.json` with bd `/v0`:

| | bd `/v0` | BDP Core |
|---|---|---|
| Operations | 46 | 11 generic (`/{id}`, `/-/create`, `/-/changes`, `/-/enumerate`, `/{id}/-/revisions`, `/{opPath}/-/call`) |
| Schemas | 102 | 114 |
| Shared | no operations; 1 schema | no operations; 1 schema |

- BDP is on bd main only, after 1.4.2: `bd serve --protocol bdp|both`, mounted at `/v-bdp`.
- bd's design note says `/v0` remains bd's own contract.
- BDP explicitly defines scopes mounted at paths ("a scope mounted at `/stores/a/`").

### 3.5 Crate survey

Source: the "Map current crates to plan" agent. Line counts are src including inline tests, then `tests/` directories.

| Crate | src | tests | Verdict |
|---|---|---|---|
| sc-beads | 8,422 | 1,989 | almost all PORT |
| sc-bd-cli | 8,079 | 5,171 | all PORT |
| bd-cache | 3,215 | 6,334 | PORT to domain (reworked) |
| bd-cache-model | 10,493 | 1,301 | split |
| bd-cache-store | 9,344 | 3,643 | REPLACED/DELETED |
| bd-cache-api | 6,832 | 2,564 | REPLACED by /v0 |
| bd-cache-cli | 6,354 | 4,745 | mostly REPLACED/DELETED |
| bd-cache-daemon | 5,903 | 2,100 | REPLACED (phase-d only) |
| bd-cache-sync | 5,046 | 4,028 | REPLACED by sc-cron and Monty |
| bd-cache-py | 3,733 | 0 | DELETED (becomes a thin /v0 client) |
| **Total** | **67,421** | **31,875** | |

- About 24,000 lines are ported (about 36%):
  - sc-beads ~7,550 and sc-bd-cli ~8,080, "mostly carried over unchanged";
  - domain ~7,500, all needing rework;
  - admin and glue ~1,000.
- About 43,400 lines are dropped.
- New code: the /v0 handlers, the bd-schema store, the outbox and conflicts, blocker closure, local IDs, sc-bd-http.
- The plan's preliminary estimate is about 38k src (−44%); plan.toml `[reduce]` baseline 67421, target 38000.
- Phase D had 184 files, about +22k/−21k, pinned to sc-runtime 0.5.0 and sc-runtime-db-sqlite 0.5.2. Its ADR is ADR-BDC-0017 (architecture.md:1197-1225).

### 3.6 Repository and process facts

- **ADR-BDC-0010**, "No consumer-specific concerns in beads-cache" (`docs/architecture.md:622`, approved 2026-10-25), is enforced by `scripts/lint_no_atm.py`. Agent tooling directories are exempt.
- **Branches and commits:** worktree `~/github/beads-cache-phase-e`, branch `plan/phase-e`.
  - Commit history: d9243c5 (plan), 02fcaf0 (briefs), e5fa06f (skeleton), 05954f2 (rendered formulas), 0db05b4 (context.md fix).
  - Records are on PR #145, branch `docs/phase-e-records`, commit 03b28a3. bcs's earlier drafts are PR #144 (branch `docs/phase-e-initial-records`, 6467113).
- **Beads:**
  - epic bdc-phase-e;
  - decision beads .1 (D-4 idle close), .2 (D-6), .3 (Q13), .15 (template tests), .16 (D-7);
  - .4 and .4.1–.4.5 record batches;
  - .5–.14 hand-made plan steps;
  - phase D epic bdc-vqt closed as superseded.
- **The hexide-plan pour fails under sc-compose 1.9.0.** The cause is sc-compose#1290, with hexide-bd#401 as the fix. The wave formulas were unaffected.

### 3.7 Records-pass-1 findings (21:56, against PR #145 and the dev beads)

**Gaps**
- REQ-1105: "one process on one loopback port" is delivered by no sprint.
- REQ-1116, REQ-1117 and ADR-1105: no sprint builds the daemon's transport selection or a recorder proving `bd serve` is never started.
- REQ-1109, 1110, 1113, 1114 and 1121: acceptance tests are missing.
- NFR-1101: no read test with bd withheld or unreachable.
- NFR-1102: no crash and restart test.

**Contradictions**
- REQ-1104: the test reads `reason`, but the body carries `code`.
- REQ-1110: `already_exists` maps to `Refused`, which has no theirs row, so it cannot become a conflict.
- REQ-1111 versus local creates: this is D-7. E1.3 pruning would delete pending local creates.
- REQ-1114 versus the copied `is_blocked` column.
- REQ-1115 versus keeping the ungated sync `BeadsBackend`.
- NFR-1102: the plan title promises delivery of every write.
- NFR-1103 versus kept template timing tests and E3.3's real bd process and socket.
- ADR-1101 versus the plan citing `integrate/phase-d` as the reference instead of the current crates.
- Stale SQL: E1.1 `CHECK (state IN ('pending','conflict','refused'))` lacks `resolved`, and the E2.2 prose omits it too.

---

## 4. Rejected options and why

| Option | Proposed by | Rejected by | Reason (verbatim where possible) |
|---|---|---|---|
| Incremental upgrade 0.1→0.7, keeping the crate layout, with phase D landing first | architect, 07:43 and 07:46 | owner | "I think you are underestimating the move.  I am taking moving to full sc-runtime tokio app" |
| Merge phase D first, then upgrade | architect (07:46 round 1, Q2) | architect at 08:44, then owner | Architect: merging 43k lines means "rewriting most of it almost straight away", "a 0.5 scaffold on develop that doesn't match the new design", "review and CI cost for code that has no future". Owner: "Abandon phase-d" |
| Monty-invoke to call bd for speed | owner, 07:59 | architect, 07:59, accepted through "1-15 yes" | "bd is a Go binary, so a Monty script would still have to start it as a separate process. The slow part, starting bd and opening Dolt on every call, stays the same." |
| Writes always go through bd, then refresh | architect (round 2, Q5) | owner | "No, bd is too slow.  We become source of truth locally" |
| `bdc` mirrors bd verbs | architect (round 2, Q3) | architect, 08:08, after the owner's "same http Openapi interface" | Stock `bd connect` to our `/v0` gives normalization "for free, because it would be bd". `bdc` keeps only `bdc cache …` and `bdc daemon`. |
| Supervising `bd serve` from the daemon, with HTTP preferred and CLI fallback | architect, 08:03 (also stated to pyr: "beads-cache will supervise a child `bd serve` process") | owner ("Why would we need to run bd serve?"), architect, 08:18 | "Reads and writes are served from the local cache … Background traffic doesn't need to be fast … Running `bd serve` ourselves would cost real code … sc-invoke doesn't cover any of that. The rule is no code without a need". pyr: a supervised child is out of sc-invoke's scope. |
| bd wins on a same-field conflict; refused writes rolled back to bd's state | architect (Q16, Q17) | owner | "conflicts keep both copies (don't throw away conflict)" |
| An invented conflict model, or a `bdc:conflict` label | architect (round 5) | owner | "Dolt has conflict resolution.  bd server is backed by dolt." → "Dolt conflict - yes" |
| BD-CACHE v3 → SQL migration | architect (Q20) | owner | "Don't worry about current schema (migration).  Current schema is reference only.  I would match bd schema." |
| One daemon per workspace per machine | architect (Q18) | owner | "One daemon per bd/dolt server (multiple dolt databases)" |
| One loopback listener per database (needs multi-listener upstream) | architect, 08:44 | architect, 08:53 | `bd connect` accepts a mount-root path (`client.go:214`, `JoinPath` :446), so one port with `/db/<name>` mounts suffices. "I won't send pyr the multiple-listener request". |
| One daemon process per database | architect, 08:44 (alternative) | architect | "doesn't match your 'one daemon per bd/Dolt server'". Owner asked "So we will need 30-50 bdc per computer?"; the answer was no, one per computer, on a single port. |
| One shared SQLite file for all databases | architect (D-4 option b) | owner | "I think one per database would offer best write performance" |
| BDP now | — | owner | "Defer". BDP is experimental and on bd main only; `/v0` stays bd's contract. |
| A sync-only trait, or two separate APIs | architect (D-3 option a: keep btit's sync trait unchanged) | owner | "I expect both bdc and btit to use async (tokio) calls"; sync only "feature flagged consistent w/ sc-runtime feature flags". Async by default, `sync` feature like sc-storage. |
| Keep the bd backend as a private fork (option B) | architect (round 2) | owner | "A) shared crate on crates.io" |
| A temporary local ID remapped after bd confirms | architect (fallback to Q15) | architect, accepted through "1-15 yes" | Messier for scripts. bd-hash IDs are final at once. |
| A collision is silently remapped, or IDs are minted only while online | architect (D-2 options b and c) | owner | "(a) conflict" |
| Claims need bd online (503), or claims are local only | D-1 options (b) and (c) | owner | "if claim succeeds offline, we move on" |
| Stored or materialized ready state | — | owner | "bd ready is a calculated number, not saved to db" |
| Treat `not_found` on a pending local id as Unavailable | bc-lead / bcs | architect | "it would hide real refusals". Replaced by the `cache_outbox_after` edges. |
| Retry refused or precondition writes "until accepted" | original ANC-E13 wording | bc-lead ruling | "retry until accepted applies to unavailable writes; refused/precondition writes are kept" |
| A `config.get` route or capability | architect's plan | bc-lead review | Not in the owner's MVP list. `bd connect` only prints a note if it fails. |
| Retire ADR-BDC-0010 and ship ATM in the product | D-6 option (b) | architect's recommendation (owner undecided) | Keep the product consumer-neutral: a generic notify hook, with the ATM script in `.sc/`. |
| Built-in messaging call, compiled-in plugin, no notification, or reuse bd hooks | ADR-BDC-1107 alternatives | architect brief | Ties the product to one consumer; a release per consumer; conflicts pile up unseen; bd never sees cache conflicts. |
| A real wave 0 now, generating the scaffold before records | architect (D-5 answer) | architect | "you asked for the plan first, then records, then code". Partly reversed by the owner at 19:49 ("you can split off scratch work"). |
| Editing failing records to pass | — | owner | "do not try to get badly written record to pass"; "5 min vs hours + lost context" |
| Wave markdown files (`wave-1.md`…) | architect, 19:52 | owner | "I don't know why you write markdown when you can simply write beads" |
| The bd formula pour | — | owner | "don't worry about pour … we will use this post mvp". Later the owner asked "can you pour now?" and the pour was attempted. |

---

## 5. Owner requests that later work dropped or contradicted

1. **The architect was to keep planning while bcs wrote records.**
   - Owner: "I want you coordinating the planning so we can start the phase.  there is a lot of work to do." (19:42), and later "I specifically had you route records to bcs at a point you had ideal context to build the plan" (21:56).
   - What happened: from 19:57 to 21:23 the architect spent the session correcting record briefs one at a time. The wave-design beads bdc-phase-e.10–.13 stayed open, and there were no prototypes for waves 2–4. The architect admitted it at 21:56.
   - Plan holes were found during record writing instead of during planning: REQ-1121, REQ-1122, the `resolved` state, D-7 and the `/v0` write definition.

2. **The plan was to be finished before records started.**
   - Owner: "Make sure plan is written before starting records" (09:25). ANC-019 says "after plan approval".
   - What happened: the owner never explicitly approved the plan (the architect asked "Do you approve the plan?" at 19:46 and got no answer).
   - The plan changed substantially while records were being written: 30 → 31 → 32 records, new outbox semantics, and a new decision D-7.

3. **The current code is reference only, with zero architectural inertia.**
   - Owner: "current design is 'reference only' … NOT something we are refactoring.  It is important that zero architectural intertial from current code in crates influance architect of what we are building." (19:39; ANC-020)
   - What happened: plan.md and its size estimate were written at 09:30, before ANC-020, on a "PORT" basis.
     - sc-beads and sc-bd-cli (~15.6k lines) are "mostly carried over unchanged".
     - D-3 "the legacy sync BeadsBackend is folded into it".
     - The dev beads list "files to copy from".
   - The plan was not re-derived after ANC-020.
   - The records pass also found that the plan cites `integrate/phase-d` as "the reference", against ADR-BDC-1101 and the owner's "Abandon phase-d".

4. **D-3: sync only behind a feature flag, async for both consumers.**
   - Owner: "if we support both sync/async in beads trait/calls, these should be feature flagged consistent w/ sc-runtime feature flags.  I expect both bdc and btit to use async (tokio) calls."
   - What happened: the records pass found that the plan keeps the ungated sync `BeadsBackend`, which contradicts REQ-BDC-1115.

5. **D-1: ready is computed, never stored.**
   - Owner: "bd ready is a calculated number, not saved to db."
   - What happened: ANC-004 and the store copy bd v74 columns, including the materialized `is_blocked` (migration 0046). The records pass flags REQ-BDC-1114 as contradicting the stored `is_blocked`.

6. **D-4: the owner asked "thoughts?" and confirmed only "one per database".**
   - The architect's 1-hour idle close was never confirmed (bdc-phase-e.1 is still open).
   - It was nevertheless written into REQ-BDC-1120 as an obligation ("closed after 1 h idle").

7. **D-6 was never decided.**
   - The owner only asked "d-6 what is no-ATM rule?"
   - ADR-BDC-1107 was written carrying ADR-BDC-0010 forward, on the architect's recommendation.
   - The owner's own wording, "Monty hook send atm message.  This is example in sc-runtime", was replaced by a generic notify hook.
   - Also, the sc-runtime example does not actually send an ATM message: `cron.py:29-32` only lists agents, and `with_atm` is documented but not implemented.

8. **Monty for bd calls.**
   - Owner: "We should use Monty-invoke to call bd (fast) if possible".
   - What happened: dropped. Monty is limited to hooks and jobs, and bd calls stay on the CLI.
   - The owner accepted the recommendation through "1-15 yes". The "if possible" was answered "not possible for speed", but no benchmark bead was cut, even though the architect promised one at 07:59 ("A planning bead would benchmark both paths").

9. **"One daemon per bd/dolt server (multiple dolt databases)".**
   - The architect later restated this as "one bdc daemon per computer, on a single port, however many databases you have" (08:53). That is a different unit: computer versus server.
   - ANC-016 keeps the owner's wording, but the records pass found that no sprint delivers the one-process, one-loopback-port topology (REQ-BDC-1105 gap).

10. **"We will need to support bd create" (ANC-008).**
    - Met only indirectly through stock `bd connect`.
    - The records pass found that the `bd create` obligation (REQ-1107) is delivered only by E3.3 task 1, and E3.3 does not list REQ-BDC-1107.
    - REQ-1110 delivery of locally created IDs is untested, and `already_exists` maps to `Refused` rather than the conflict the owner chose in D-2 ("(a) conflict").

11. **"Upgrade to 1.4.2 (released today)".**
    - The host still runs bd 1.3.4. The architect asked at 20:01 who upgrades it and got no answer.
    - E3.3's real-bd test needs 1.4.2.
    - E3.3 also uses a real bd process and socket, which contradicts the deterministic-test rule (NFR-BDC-1103) and the global "Flaky tests are prohibited" instruction.

12. **The deterministic-test rule** (the user's global CLAUDE.md: a flaky test "must be re-designed to be deterministic").
    - The sc-runtime template's timing and process tests are kept in the tree and skipped by name ("Never edit the template tests", bdc-phase-e.15), awaiting upstream run-eztf.
    - They are not redesigned. The records pass flags this as contradicting NFR-BDC-1103.

13. **"Size estimate when design finalized"** (Q23).
    - A preliminary 38k target (−44%) was put into plan.toml `[reduce]` at 09:30, before the design was final.
    - E3.4 carries a guessed −40,000-line deletion budget.

14. **"btit tomorrow"** (Q13).
    - The shared-crate records (REQ-1115–1117, ADR-1106) were written and published on PR #145 before the btit review.
    - Whether `dolt.rs` and `locks.rs` stay (D-3) is still unresolved.

15. **Process slips the owner corrected during the session.** These are resolved, but they show drift.
    - The architect ran req-author himself ("I did NOT tell you to run req-author.  I told you to delegate this to bcs").
    - The anchors were first written into intent.md ("you recorded my words as intent.md?").
    - The architect planned wave markdown files ("I don't know why you write markdown when you can simply write beads").
    - The architect wrote no planning beads at all after the owner's "don't worry about pour" ("do you have sprint bd written following /hexide-bd-planning ?").

16. **"I want every bead to contain the preliminary direction" and "batches of 5-8 records per bead".**
    - Done: five batch beads, of 6, 7, 7, 5 and 5 records.
    - Two later records (REQ-1121, REQ-1122) were added to batch .4.2, which made it 9.

### 5.1 Section 0 merged items checked against the current plan

Checked at `plan/phase-e` **8e3e47f** ("records pass 1 fixes"). Sources were `docs/plans/phase-e/plan.md`, `plan.toml` and `record-briefs.json`, plus the 69 beads under `bdc-phase-e` from `bd list --all`. That commit landed after the items above were written, so some section 5 items are partly fixed:
- transport selection is now in E1.4 and E3.4;
- the loopback topology is in E1.4;
- the plan no longer names `integrate/phase-d` as the reference (plan.md:40).

Every merged item not listed below is reflected in plan.md and in the beads.

**Flagged:**
1. **0.5 #4 / D-4, the idle close.** The owner never confirmed it, yet it is written as a requirement: plan.md:348, plan.md:388 and REQ-BDC-1120. Decision bead bdc-phase-e.1 is still open.
2. **D-7 is not in the plan.** It is missing from plan.md §9 (no "D-7" anywhere in plan.md). It exists only as bead bdc-phase-e.16 (open), in record-briefs.json and in batch bead bdc-phase-e.4.2. REQ-BDC-1111 stays held, and the plan's prune step (E1.3) still conflicts with local creates.
3. **0.2 #2 and ANC-020, reference only.** The plan still frames the work as ports:
   - plan.md:31-35 has the module map "port of `crates/sc-beads`", "port of `crates/sc-bd-cli`" and "port of `bd-cache` … domain";
   - plan.md:42 says "About 24k are worth porting".
   This is the architectural inertia the owner prohibited.
4. **0.5 #3 / D-3.** plan.md:32 leaves `dolt.rs` and `locks.rs` to "btit's call", so the trait shape is not yet settled. Q13 is still open: the btit architect has not reviewed REQ-1115–1117 or ADR-1106.
5. **0.2 #16-17, the conflict hook.** The owner's "(Monty hook send atm message.  This is example in sc-runtime)" became a generic notify host (plan.md:201-209). This rests on D-6, which is still open (bdc-phase-e.2; plan.md:389). The sc-runtime example does not send messages.
6. **0.1 #8 / 0.2 #12, Monty for bd calls.** The owner's request was declined. The benchmark the architect promised at 07:59 does not exist: there is no "benchmark" anywhere in the plan files or beads.
7. **0.2 #21, upstream first.** plan.md §6 lists U-1 and the settled items. There is no upstream bead for the local notify host, and the beads carry no pointer to the three accepted sc-runtime template requests (run-eztf, run-fmph, run-l5es); they appear only in bdc-phase-e.15. The template's nondeterministic tests are skipped, not redesigned.
8. **0.2 #23, size.** plan.toml:13 sets `target = 38000` (preliminary) although the owner said "Size estimate when design finalized". The design is not final: wave-design beads bdc-phase-e.10–.13 are open.
9. **0.2 #4, pin 1.4.2.** No bead or plan step upgrades the bd on this host (1.3.4), which E3.3 needs. The owner has not answered the question.
10. **0.2 #18, one daemon per bd/Dolt server.** plan.md never states the one-process, one-loopback-port rule: "loopback" does not appear in plan.md. Only bead E1.4 mentions loopback.
11. **0.5 #1, ready is never stored.** plan.md:99 copies bd v74 columns unchanged, so `is_blocked` is still stored. E1.1 mentions `is_blocked`, but verify that the bead text forbids reading it.
12. **0.2 #20, no BD-CACHE v3 migration.** Consistent everywhere. The 0.2 #20 original text also had "Cron schedules are rewritten for sc-cron 0.7"; that item correctly fell away with no migration. Not a flag; noted for completeness.
