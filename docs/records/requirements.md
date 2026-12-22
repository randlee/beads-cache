# Requirement: sc-runtime workspace

**Status:** Proposed  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** beads-cache maintainers  

---

## REQ-BDC-1101: sc-runtime workspace

**Status:** Proposed  

### Requirement Statement

**MUST statements:**

- The workspace MUST be generated from the sc-runtime 0.7 template.
- Every local runtime, storage, transport and process-supervision layer MUST be replaced by sc-runtime.

### Rationale

ANC-E01, Phase E intent (Q1, Q2), records the owner's words: “I am taking moving to full sc-runtime tokio app” and “I would generate scaffolding”. Workspace generation and replacement of local framework layers are the two source obligations for this concern. This record remains Proposed pending approval of the Phase E plan.

### Success Criteria

**Acceptance Criteria:**

- [ ] The workspace's generation provenance identifies the sc-runtime 0.7 template.
- [ ] A review of runtime, storage, transport and process-supervision implementations finds sc-runtime replacing every local layer in those categories.

# Requirement: bd HTTP client compatibility

**Status:** Proposed  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** beads-cache maintainers  

---

## REQ-BDC-1102: bd HTTP client compatibility

**Status:** Proposed  

### Requirement Statement

**MUST statements:**

- The daemon MUST serve each implemented `/v0` operation according to bd 1.4.2's `openapi.v0.yaml`.
- An unmodified bd 1.4.2 client using `bd connect` MUST be able to connect to the daemon.

**MUST NOT statements:**

- `GET /v0/beads/context` MUST NOT advertise an operation that the daemon does not implement.

### Rationale

ANC-E05 requires the daemon to serve bd's own HTTP interface so stock clients can use it as a local bd server. Its source asks, "Do we could implement the same http Openapi interface?" The pinned contract and capability advertisement let those clients distinguish the implemented subset. Routing follows the sc-runtime architecture seams identified by ANC-E05.

### Success Criteria

**Acceptance Criteria:**

- [ ] Exercise each implemented `/v0` operation against the bd 1.4.2 `openapi.v0.yaml` contract and verify its requests and responses conform.
- [ ] Connect an unmodified bd 1.4.2 client to the daemon using `bd connect` and verify connection succeeds.
- [ ] Read `GET /v0/beads/context` and verify every advertised operation is implemented by the daemon.

# Requirement: MVP HTTP operation boundary

**Status:** Proposed  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** beads-cache maintainers  

---

## REQ-BDC-1103: MVP HTTP operation boundary

**Status:** Proposed  

### Requirement Statement

**MUST statements:**

- The daemon MUST serve the MVP operation set.
- For every bd operation outside the MVP operation set, the daemon MUST return bd's 404 response.

### Rationale

ANC-E06 defines the minimum operation boundary: healthz, context, ready, blocked, issues list/query/get, dependencies list, create, patch, close, reopen, comments, dependencies add, claim, release and heartbeat. Its owner instruction is “Error for mvp” for other bd operations.

### Success Criteria

**Acceptance Criteria:**

- [ ] A request for each operation in the MVP operation set reaches that operation.
- [ ] Requests for bd operations outside the MVP operation set receive bd's 404 response.

# Requirement: bdc administrative command surface

**Status:** Proposed  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** beads-cache maintainers  

---

## REQ-BDC-1104: bdc administrative command surface

**Status:** Proposed  

### Requirement Statement

**MUST statements:**

- `bdc` MUST expose only `bdc cache …` administrative commands and `bdc daemon`.
- bd verbs MUST run through stock `bd` connected to the daemon.

### Rationale

ANC-E07 assigns bead operations to stock `bd` connected to the daemon and keeps cache administration and daemon control in `bdc`. The owner's stated goal is to normalize the CLI with bd; this division preserves bd's command interface without duplicating it in `bdc`.

### Success Criteria

**Acceptance Criteria:**

- [ ] Enumerating `bdc` command paths finds only `bdc cache …` administrative commands and `bdc daemon`.
- [ ] A supported bd verb invoked with stock `bd` connected to the daemon runs against that daemon.

# Requirement: Local writes and durable delivery

**Status:** Proposed  
**Version:** 1.0.0  
**Created:** 2026-12-22  
**Last Updated:** 2026-12-22  
**Owner:** beads-cache maintainers  

---

## REQ-BDC-1105: Local writes and durable delivery

**Status:** Proposed  

### Requirement Statement

**MUST statements:**

- The daemon MUST commit each local change and its durable outbox entry in the same transaction.
- The daemon MUST return the write result after the local commit without waiting for bd to accept the change.
- The daemon MUST push eligible outbox changes to bd in per-issue commit order.
- For eligible outbox changes deferred because bd is unavailable, the daemon MUST retry delivery until bd accepts them or returns a refusal or precondition failure.

### Rationale

Source: ANC-E13. The owner's words are "No, bd is too slow. We become source of truth locally" and "Cache allows us to work if server vpn drops or WiFi flakey." Local completion keeps writes available without a working connection to bd; the durable outbox carries those changes to bd afterward. Phase E plan §3.3 and task E2.2 clarify the delivery order as strict per-issue commit order. Plan §3.3 resolves cross-issue delivery dependencies: each entry depends on pending creates of locally created issues it references through a dependency-add target, a create's parent or dependencies, or a child ID. Those dependencies keep an entry pending until every prerequisite create is confirmed, including when a prerequisite enters conflict or refusal. The eligibility condition preserves this order without asserting independence between different issues. ANC-E16 and plan §3.3 qualify ANC-E13: only unavailable deferrals are automatically retried. A refused or precondition-failed write is retained with base, ours and theirs for resolution, rather than retried automatically; the full conflict lifecycle is outside this initial record.

### Success Criteria

A controlled backend and local transaction observations establish the local completion, durability and delivery behaviour.

**Acceptance Criteria:**

- [ ] A locally committed change has its corresponding durable outbox entry in the same transaction.
- [ ] With bd acceptance withheld by a controlled backend, a locally committed write returns its result.
- [ ] A controlled backend observes eligible changes to the same issue delivered in their local commit order; a change referencing a locally created issue remains pending until that issue's create is confirmed.
- [ ] A controlled backend that reports unavailable and later accepts a change observes retries until acceptance; a refusal or precondition failure ends automatic retries.
