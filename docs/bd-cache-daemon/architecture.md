# bd-cache-daemon

The daemon is the only process that opens the cache file (ADR-BDC-0017). `bdc` and `bd-cache` do not open SQLite. They start the daemon on first use and post the original request JSON. The daemon calls `bd_cache_api::decode`. It does not accept an already-decoded `Request`.

The package is `crates/bd-cache-daemon` (`bd-cache-daemon`). Sprint d-3 moved it out of `app/crates/daemon` and deleted `app/`. This document is the crate-level record. It does not add a `REQ-BDC` id and it is not `docs/bd-cache-daemon/requirements.md`. The requirement trace is the existing ids named in ADR-BDC-0017.

## Transport

A Unix release build binds a Unix socket only and rejects `tcp:` before bind. The path comes from `bd_cache_api::daemon_socket_path`, the one function the CLI and the Python handle both call. The directory is a short platform runtime directory (`BD_CACHE_RUNTIME_DIR`, else `XDG_RUNTIME_DIR` when the full path fits `SUN_LEN` 104, else the C library's `P_tmpdir`). It is not a path spelled as `/tmp`, and it is not under the repository. Windows binds `tcp:127.0.0.1` only, publishes the bound port in the endpoint file, and rejects `uds:`. A failed start is still `DAEMON.NOT_RUNNING`. The generation hashes the repository path, the `bd` binary, `$BEADS_DIR`, the canonical settings overlay, the bytes of `.beads/bd-cache.toml`, and the client environment fingerprint. A change of those stops the previous daemon for that repository and starts another. After `SIGTERM`, the replacement waits the runtime drain (30s plus 1s) and then escalates.

The body is `{"command","request","settings","client_pid"}`. `request` is the JSON the client built. `settings` is the overlay of flag and `BD_CACHE__*` values, and the Python sync-alert side channel. `client_pid` is the client process the tick lease records. `POST /ops/bdc` accepts a body of 128 MiB. The 64 MiB ingest check stays. The daemon still reads `.beads/bd-cache.toml` and `metadata.json` through the d-2 file layers. A missing `bd-cache.toml` is valid. A `bd` key in that file is ignored.

`sc-transport` 0.5 `Client::post` has a fixed 2 second timeout and no public setter. The product CLI posts with `reqwest`. A Unix release build uses the Unix-socket client. Windows posts to the published `tcp:127.0.0.1` endpoint. A start that never accepts that endpoint is `sc_transport::CODE_DAEMON_NOT_RUNNING`.

## `DAEMON.NOT_RUNNING`

A start that never accepts its endpoint is a client transport error, not an `ApiError` and not a row of `docs/bd-cache-cli/contract.md` §4. The CLI emits one sc-command failure envelope: kind `unavailable`, code `DAEMON.NOT_RUNNING`, exit 3. `retryable` is yes. sc-command 0.5 `OpError` denies unknown fields, so `retryable` is carried as `details.retryable`, not as a sibling of `kind` and `code`.

`bdc` and the Python `Cache` handle both start the daemon on first use. They compute the same socket, forward the client `HOME` when the client has one, and report the cache file the daemon opened (`cache status`'s `cache_path`). A daemon that starts with no client stays deferred.

## What the route runs

`POST /ops/bdc` closes over the d-2 cache and `Cron<SharedDb>`. `cache cron run --once` runs every due row and returns `TICK_RUN_FAILED` with `details.rows` when any row fails. `cache cron run` without `--once` starts the scheduler on a daemon task and returns `{started: true}`; the request handler does not sit inside the 30s cap. `cache cron run --once` and `cache tick` each run on a detached daemon task, so sc-runtime's private 30s handler cap cannot cancel them or kill the hook. The HTTP reply can still be `RUNTIME.REQUEST_TIMEOUT` when the task outlives that cap. The client then reports that the outcome is unknown and the work may still be running. The configured deadline is not shortened to 30s. The tick lease is deleted through `SharedDb` when that task ends, not from `Drop`. The schedule version is written with `SharedDb::apply_schema` and read once through the reader pool. The other front-end verbs call `crate::sync::front_end::execute`. Every other request calls `bd_cache_api::execute` or `execute_health` on a blocking thread, because `SqliteStore` cannot run on the async runtime. Those returns are already `ApiError`. The daemon wraps them in the envelope and does not call `FrontEnd::api_error` on them. A poisoned cache mutex is `STORE_FAILED`.

Schema `user_version` stays 3. `base_entry` and `last_applied_at` are each one pooled read snapshot. There is no long-lived `file_reads` connection. No `SnapshotRead` type is added. ADR-STORE-0004 is not amended. No ADR is marked Approved by this sprint.
