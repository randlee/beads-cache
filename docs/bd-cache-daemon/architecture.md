# bd-cache-daemon

The daemon is the only process that opens the cache file (ADR-BDC-0017). `bdc` and `bd-cache` do not open SQLite. They start the daemon on first use and post the original request JSON. The daemon calls `bd_cache_api::decode`. It does not accept an already-decoded `Request`.

The package currently builds as `app/crates/daemon` (`bd-cache-daemon`). The sprint fold moves that package to `crates/bd-cache-daemon` and deletes `app/`. This document is the crate-level record. It does not add a `REQ-BDC` id and it is not `docs/bd-cache-daemon/requirements.md`. The requirement trace is the existing ids named in ADR-BDC-0017.

## Transport

macOS Unix socket only. The socket is `/tmp/bdc-{generation}.sock`. A path under the repository exceeds the platform `SUN_LEN` (104), so the socket does not live next to the cache file. The generation is the repository path, the `bd` binary, the explicit settings overlay, and the bytes of `.beads/bd-cache.toml`. A change of those stops the previous daemon for that repository and starts another.

The body is `{"command","request","settings"}`. `request` is the JSON the CLI built. `settings` is the overlay of flag and `BD_CACHE__*` values. The daemon still reads `.beads/bd-cache.toml` and `metadata.json` through the d-2 file layers. A missing `bd-cache.toml` is valid. A `bd` key in that file is ignored.

`sc-transport` 0.5 `Client::post` has a fixed 2 second timeout and no public setter. The product CLI posts with `reqwest`'s Unix-socket client, which is the same stack, and classifies a missing socket with `sc_transport::CODE_DAEMON_NOT_RUNNING`.

## `DAEMON.NOT_RUNNING`

A start that never accepts the socket is a client transport error, not an `ApiError` and not a row of `docs/bd-cache-cli/contract.md` §4. The CLI emits one sc-command failure envelope: kind `unavailable`, code `DAEMON.NOT_RUNNING`, exit 3. `retryable` is yes. sc-command 0.5 `OpError` denies unknown fields, so `retryable` is carried as `details.retryable`, not as a sibling of `kind` and `code`.

`bdc` starts the daemon on first use. The Python `Cache` handle is the other starter named by this phase; that client is not folded in this tree yet. A daemon that starts with no client stays deferred.

## What the route runs

`POST /ops/bdc` closes over the d-2 cache and `Cron<SharedDb>`. `cache cron run` and `cache tick` run the sync job. `cache cron run` without `--once` keeps the scheduler up until the client drops the socket, then cancels it. The other front-end verbs call `crate::sync::front_end::execute`. Every other request calls `bd_cache_api::execute` or `execute_health` on a blocking thread, because `SqliteStore` cannot run on the async runtime. Those returns are already `ApiError`. The daemon wraps them in the envelope and does not call `FrontEnd::api_error` on them.

Schema `user_version` stays 3. `base_entry` and `last_applied_at` are not one snapshot. `file_reads` stays. No `SnapshotRead` type is added. ADR-STORE-0004 is not amended. No ADR is marked Approved by this sprint.
