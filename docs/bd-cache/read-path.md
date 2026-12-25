# bd-cache Read Path

Status: approved (REQ-CORE-0201..0207 and ADR-CORE-0201..0206, lead
ruling, bc-lead, 2026-10-24; ADR-CORE-0206 is the a-7 amendment). Crate-local requirements and decisions (domain
code `CORE`) for the read path of `bd-cache`: `get`, `entry`, `refresh`,
`list`, `ready`, `sync`, `resolve`, `prune` and `status`. Indexed from
[`architecture.md`](architecture.md); the shared helpers they call (`call`,
`outage`, `view`, `backend_check`, `miss`) are REQ-CORE-0001..0004 and
ADR-CORE-0001..0002 there. Repo-level context:
[`../requirements.md`](../requirements.md),
[`../architecture.md`](../architecture.md).

| File | Contents |
|---|---|
| `src/get.rs` | `get`, `cached` (a-7: no bd call, no miss fill), `entry` |
| `src/list.rs` | `list` |
| `src/refresh.rs` | `refresh`, `check_requested` |
| `src/sync.rs` | `sync` |
| `src/ready.rs` | `ready`, the adjustment engine (`adjusted`), `fetch_base`, `row_view`, `blocked_state` (a-7: the bead's blocked state without adjusting the whole base), `scope_for`, `require_known` |
| `src/resolve.rs`, `src/prune.rs`, `src/status.rs` | store delegations |

Tests: `tests/read_get.rs`, `tests/read_ready.rs`, `tests/read_journal.rs`,
`tests/sync_rows.rs`, `tests/sync_contract.rs`.

## Requirements

### REQ-CORE-0201: get and entry

**Status:** Approved (lead ruling, bc-lead, 2026-10-24)

`get(id, miss_timeout)` answers a cached bead from the store with its
pending entries replayed and starts no backend call. A miss makes one
`miss::fill` under `miss_timeout` (else `miss_fill_timeout`) and stores the
row with no scope membership; a bead bd does not know is `NOT_FOUND`. The
reply carries `stale`, `blocked` from the bead's scope's adjusted base, the
scope's `last_ok_at`, the number of pending entries and the outage, and
`GetReply.scope` (sprint b-1): the scope the blocked state is read in, that is
the view's phase when that scope is known, else the first known scope that
holds the view, and `None` outside every scope. It reads the scope registry,
never the scope's members, so a cached `get` stays within NFR-BDC-0001; it is
not serialized, so the 0.1 `get` dict keeps its keys (REQ-BDC-0910).
`entry(seq)` returns the entry in any state, `NOT_FOUND` for an unknown seq;
`entry_by_key(key)` (sprint b-1) the same by idempotency key.

**Refines:** REQ-BDC-0001, 0202, 0908, 0902; ADR-BDC-0005
**Acceptance evidence:** `test_miss_fetches_once_then_serves_from_cache`,
`test_miss_on_unknown_bead_is_typed`, `a_miss_is_bounded_by_the_callers_timeout`,
`get_and_list_replies_carry_stale_per_row_and_the_scopes_last_ok_at`,
`ready_replies_carry_the_scopes_last_ok_at`,
`get_replays_pending_entries_and_counts_them`,
`replies_carry_the_outage_while_one_holds`,
`entry_returns_an_entry_in_any_state`,
`get_reply_scope_is_the_beads_scope_and_none_outside_every_scope`
(`tests/read_get.rs`);
`entry_by_key_answers_every_state_and_not_found_for_an_unknown_key`
(`tests/write_returning.rs`).

### REQ-CORE-0202: list

**Status:** Approved (lead ruling, bc-lead, 2026-10-24)

`list(scope, status, label)` returns the scope's cached rows by id, each
with its pending entries replayed and filtered on that view, with `stale`,
`blocked`, the scope's `last_ok_at` and the outage. A scope never
configured or synced is `SCOPE_UNKNOWN` naming the known scopes. Starts no
backend call.

**Refines:** REQ-BDC-0203, 0902, 0909
**Acceptance evidence:** `list_filters_by_status_and_label_on_the_view`,
`list_of_a_scope_never_configured_or_synced_is_scope_unknown_naming_the_known_scopes`,
`sync_then_list_of_an_unconfigured_phase_works`.

### REQ-CORE-0203: refresh

**Status:** Approved (lead ruling, bc-lead, 2026-10-24)

`refresh(ids, timeout)` makes one `list_by_ids` of all the ids (all
statuses) through `call(Refresh)` under `timeout`, checks the answer as a
whole, stores it forced with membership unchanged, and returns the views in
request order without repeats; ids bd does not know are absent. A cut or an
unreachable backend is `BD_UNAVAILABLE`; an empty `ids` makes no call.

**Refines:** REQ-BDC-0907, 0008
**Acceptance evidence:** `refresh_reads_fresh_rows_past_a_stale_cache_and_returns_them_with_the_overlay`,
`refresh_is_bounded_by_its_timeout_and_an_empty_refresh_calls_nothing`,
`a_bad_row_in_a_refresh_or_miss_fill_stores_nothing`.

### REQ-CORE-0204: sync

**Status:** Approved (lead ruling, bc-lead, 2026-10-24)

`sync(scope, d)` registers the scope, runs `backend_check::run`, lists the
scope with the cursor `last_ok_at - 2 min` once a sync has succeeded,
checks the answer as a whole and stores it unforced, re-reads stale rows
forced, refreshes the ready base, and records `last_ok_at` as the sync's
start time. Failures follow ADR-CORE-0202.

**Refines:** REQ-BDC-0501, 0502, 0503, 0504, 0008, 0909; ADR-BDC-0005
**Acceptance evidence:** `tests/sync_rows.rs`, `tests/sync_contract.rs`.

### REQ-CORE-0205: Ready base and local adjustment

**Status:** Approved (lead ruling, bc-lead, 2026-10-24)

Each sync stores the scope's base from `list_blocked` and `list_ready`, with
the instant taken before the first of the two; a failed or cut fetch keeps
the previous base, marked stale. `ready(scope, None)` makes no backend
call: it applies the rules of ADR-CORE-0201 to the base and reports
`unknown` when there is none. Every `ready` reply carries the scope's
`last_ok_at` (`sync_state(s).last_ok_at`; only a sync moves it, a fresh
answer does not). `get`, `list` and `ready` rows take `blocked`
from the same adjusted base; ready ids with no cached row are only in
`missing_rows`.

**Refines:** REQ-BDC-0904, 0911; ADR-BDC-0002
**Acceptance evidence:** the `rule_*` tests and
`with_bd_unreachable_a_journaled_close_of_the_only_blocker_makes_the_depender_ready_at_once`,
`only_entries_pending_or_applied_at_or_after_fetched_at_adjust_the_base`,
`a_scope_with_no_ready_base_reports_unknown`,
`rows_carry_blocked_from_the_adjusted_base_and_a_ready_id_without_a_row_is_only_in_missing_rows`
(`tests/read_ready.rs`); `each_sync_stores_the_ready_base_fetched_after_the_rows`,
`a_failed_list_blocked_or_list_ready_keeps_the_previous_base_marked_stale`,
`after_a_cached_blocker_closes_in_bd_one_sync_makes_its_depender_ready_and_reopen_blocks_it`,
`after_a_blocker_outside_every_scope_closes_in_bd_one_sync_makes_its_depender_ready`,
`a_child_of_a_blocked_parent_is_not_ready` (`tests/sync_rows.rs`).

### REQ-CORE-0206: Bounded fresh ready

**Status:** Approved (lead ruling, bc-lead, 2026-10-24)

`ready(scope, Some(limit))` makes both base calls under one deadline
`limit` from the call. If both answer, the base is replaced and the reply is
`Fresh { fetched_at }` with the new base's fetch instant, still adjusted
by the journal; if not, the reply is the cached
adjusted answer (or `unknown`) with `read_fallback` naming the failure, and
it returns by the limit. An expired limit is a cut and records no outage.

**Refines:** REQ-BDC-0912; ADR-BDC-0002, 0005
**Acceptance evidence:** `bounded_fresh_ready_returns_bds_answer_and_refreshes_the_base`,
`bounded_fresh_ready_falls_back_to_the_cached_answer_at_the_limit_without_an_outage`,
`bounded_fresh_ready_on_an_unreachable_backend_falls_back_and_records_the_outage`,
`no_base_and_no_fresh_answer_is_unknown`.

### REQ-CORE-0207: resolve, prune, status and the announcement state

**Status:** Approved (lead ruling, bc-lead, 2026-10-24)

`resolve`, `prune` and `status` apply the store's rules at the clock's
time (ADR-CORE-0205); the announcement passthroughs on `Cache` (a-1's
`lib.rs`) reach the store unchanged. `resolve` stores the note in the entry's
`note` (`resolved by <actor>: <note>`) and leaves `last_error` as it was
(sprint b-1); the 0.1 `entry` dict still shows the note appended to
`last_error`. `journal_counts` (sprint b-1, contract §6) is the store's one
grouped query: the journal by state, in total, per scope and unscoped.

**Refines:** REQ-BDC-0601, 0602, 0603, 0902
**Acceptance evidence:** `tests/read_journal.rs`;
`journal_counts_equal_a_hand_count_with_unscoped_entries`
(`tests/write_returning.rs`);
`a_get_miss_outside_every_scope_is_stored_with_no_membership_and_swept_by_prune_once_it_has_no_open_entry`.

## Phase E record register

The preceding implementation context is reference material for the pre-Phase E code. Its record sections have been removed. The replacement [Phase E record set](../records/) governs the new application.
