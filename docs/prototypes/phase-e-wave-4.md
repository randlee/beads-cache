# Phase E wave 4 prototype

This scratch branch demonstrates the HTTP adapter, typed administration surface,
CLI and MCP registration, Python client and backend-selection seam. It is a
design prototype. It does not prove the real bd round trip or perform cutover.

## Source and scaffold

The branch started with the wave 1 async contract at `67f1e5f`, rebased onto
`plan/phase-e`. It reuses bct's exact scaffold commits, in order: `ee3c503`
(untouched generation) and `65f042d` (widget removal). That scaffold was generated
from sc-runtime release-candidate-v0.7.1 at `e268652`; it is not a claim that the
final release is published.

The unreferenced consumer-specific cron example from that scaffold is removed
in the prototype commit. Keeping it made the existing product-boundary lint
fail; the unmodified generated version remains in the first scaffold commit.

The runtime is used through local Cargo patches for that checkout. No runtime
source was copied or modified. Set `PATCHES` to the local patch configuration
when reproducing app commands. This machine used
`/tmp/bdc-wave2-runtime-patches.toml` pointing at the e268652 checkout.

## Implemented seams

| Path | Behavior demonstrated |
| --- | --- |
| `crates/sc-bd-http/` | Five async backend methods, all nine write variants, generated bd 1.4.2 request/response types, string revisions, chunk limits, collision refetch, typed refusals and unavailable classification |
| `app/crates/api-types/src/cache.rs` | Eight typed admin requests and the single `ADMIN_OPS` list |
| `app/crates/cli/src/cache.rs` | `bdc cache scopes/sync/outbox/conflicts/cron`; operation names come from the typed constants |
| `app/crates/daemon/src/ops.rs` | Each cache operation registered once; HTTP descriptions and MCP tools derive from that registry |
| `app/crates/daemon/src/transport.rs` | Remote HTTP selection, pinned project identity and injected token environment; explicit CLI factory supplied by the earlier-wave consumer |
| `app/api/` | Generated OpenAPI and MCP snapshots: eight cache tools and six cron tools |
| `python/` | Seventeen stdlib HTTP methods, typed problem exception, injectable transport and pure Python wheel |

The public binaries are `bdc` and `daemon`. CLI and daemon retain their common
`beads-cache` runtime/config identity, so changing the executable name does not
break endpoint discovery. A merged-row file is read only by the CLI; the daemon
receives JSON and no client path.

`HttpBackend::new(base, token, project_id, clock)` uses the architect's ruling
01MAG4R93N3SX1RYB2CWRT345W. Some(project_id) stamps every request; None omits the
header, as bd permits. The legacy ProjectRef argument is not repurposed as an ID.
Requests share the caller's deadline across chunks and conflict refetches. There
are no environment reads, process launches, sleeps or explicit retries in the
HTTP crate. Tests replace the HTTP execution boundary with controlled replies;
no socket or server scheduling is required.

## Explicit dependencies and stubs

The old prototype contract predates the planned E0.2 API. PageQuery is a
compatibility alias of ListQuery and still lacks the later parent/status fields.
The dependency return type was adjusted to stored v0::Dependency, preserving
metadata rather than parsing responses as the request-only DependencyEdge.
The full mutable fake and shared async contract harness are not present in the
inherited prototype; the HTTP tests exercise controlled requests directly.

Earlier-wave prototypes have no durable scope administration, outbox or conflict
APIs. Every admin handler therefore returns CACHE.NOT_READY. CacheOutput is an
opaque response placeholder, not a completed domain response model. No stub
reports a successful store change. The CLI factory in transport selection is
injected because the inherited sc-bd-cli has no async implementation yet; this
selection helper is not wired into the template's live composition root.

E3.3's real write round trip remains unproved: the installed bd is 1.3.4, and the
required earlier-wave daemon routes/store/pusher are unavailable. No fake corpus
comparison is presented as end-to-end acceptance. The app remains under app/;
no legacy crate was deleted and no publication dry run or release was attempted.
E3.3 and E3.4 remain the existing implementation tasks for those steps.

## Design corrections returned to the architect

| Finding | Accepted correction |
| --- | --- |
| ProjectRef has no project_id | Optional pinned project_id belongs to HttpBackend construction; no change to btit's ProjectRef |
| E3.3 asserted create status 201 | bd 1.4.2 createIssue returns 200 |
| CLI dependency corpus rows are expanded targets, while HTTP returns stored edges | Compare source/target/type relations and validate required stored Dependency fields, ignoring optional edge IDs |
| Brief placed snapshots under app/crates/daemon/api | Template writer and tests use app/api; the bead and plan were updated |

The dependency-corpus correction is based on bd v1.4.2 commit
`ce62805ad0bad50d7dd811df43b2e604117c28d7`, its flat/dep_list.json corpus and
internal/httpapi/spec/openapi.v0.yaml. The status/replay corrections were accepted
in ruling 01MAG5H417A5N8ZA6BZV87RVDK; snapshot paths were accepted in
01MAG5J61FA7B39KJ63Y0FYXKA (plan commit 4971a24).

## Validation

The checked-in tests use controlled inputs. HTTP tests have scripted transport
replies and a ManualClock; CLI merged-row tests use a caller-owned temporary
file; backend selection reads an injected environment closure. No CPU load or
stress run was used.

| Check | Result |
| --- | --- |
| HTTP adapter | 10 tests pass; strict Clippy passes |
| Inherited async contract compatibility | 6 tests pass |
| CLI | 11 unit tests pass; final four operation tests refreshed after name derivation |
| Backend selection | 3 tests pass |
| MCP list and client-path exclusion | 1 test passes |
| API snapshots and descriptions | 3 tests pass |
| Python thin client | 23 tests pass; universal pure Python wheel builds |
| App static checks | Formatting and strict Clippy pass for the four touched crates |

```sh
# Repository root
cargo test -p sc-bd-http --jobs 2 -- --test-threads=1
cargo clippy -p sc-bd-http --all-targets --jobs 2 -- -D warnings
cargo test -p sc-beads --test v0_backend --jobs 2 -- --test-threads=1
cargo fmt -p sc-bd-http -p sc-beads -- --check

# app/; PATCHES points at local RC checkout paths
cargo --config "$PATCHES" test -p beads-cache-cli --lib --jobs 2 -- --test-threads=1
cargo --config "$PATCHES" test -p beads-cache-daemon --lib transport::tests --jobs 2 -- --test-threads=1
cargo --config "$PATCHES" test -p beads-cache-daemon --test mcp_tools --jobs 2 -- --test-threads=1
cargo --config "$PATCHES" test -p beads-cache-daemon --test api_snapshots --jobs 2 -- --test-threads=1
cargo clippy --config "$PATCHES" -p beads-cache-api-types -p beads-cache-cli -p beads-cache-daemon -p beads-cache-service --all-targets --jobs 2 -- -D warnings
cargo fmt --all -- --check

# python/
uv run pytest -q
uv build --wheel
```

Pass the config after the external clippy subcommand: the global-before-clippy
form did not apply these local RC patches. Root Cargo commands emit an inherited
v0.1.0 git-checkout template-manifest diagnostic but still finish their targeted
builds successfully. Full legacy-workspace testing and the template's process/
timing suites are not claimed here.
