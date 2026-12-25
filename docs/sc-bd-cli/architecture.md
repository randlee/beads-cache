# sc-bd-cli Architecture

Status: approved (lead ruling, bc-lead, 2026-10-24). Repo-level context:
[`../architecture.md`](../architecture.md), ADR-BDC-0004, ADR-BDC-0005 and
ADR-BDC-0007; the contract it implements is
[`../sc-beads/architecture.md`](../sc-beads/architecture.md). Created by sprint a-2.

## Layout

| Module | Contents | Origin |
|---|---|---|
| `backend`, `dolt` | `BdCli` (`BeadsBackend`, `CliBackend`, `DoltOperations`), `BD_RELEASE_SOURCE`, Dolt detection, `DoltMode` | btit-bd, with the clock field and constructors of ADR-BDCLI-0002 |
| `runner`, `run`, `probe`, `path`, `command`, `locks`, `ops` | `CliInvoker` / `CliRunner`, argv assembly and spawns, the `--version` probe, the extended `PATH`, `ProjectLocks`, the crate-private `ChildEnv` (ADR-BDCLI-0004), one function per issue operation | btit-cli, with `tracing`, `CliInvoker::run_bounded` and `CliInvoker::set_child_var` |
| `cache` | `CacheBackend for BdCli`: exit-status classification, guards on close, fingerprint parsing | new |
| `argv` | the argv of every cache call, as pure functions | new |
| `bounded` | `run_bounded` and `BoundedError`: the deadline-bounded process run | new |
| `shutdown` | the process-wide shutdown request every bounded call observes (RSH-001) | new |
| `process_group` (Unix) | `kill` and `exists` of a process group through `kill(2)` (RSH-002) | new |
| `testing` (feature `test-support`) | `RecordingInvoker` (btit's, plus `run_bounded`), `FakeBd` | btit-cli's `testing`, new |

The crate depends on `sc-beads` (workspace crate), `serde_json` and `tracing`
(both already workspace dependencies of `sc-beads`); with `test-support` it enables
`sc-beads/testing`. It does not depend on `bd-cache-model`, which the
architecture's Boundaries table forbids (the CI boundary check counts
dev-dependencies too).

## Phase E record register

The preceding implementation context is reference material for the pre-Phase E code. Its ADR records have been removed. The replacement [Phase E record set](../records/) governs the new application.
