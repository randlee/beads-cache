# bd-cache-cli Architecture

Status: Approved (lead ruling S60, bc-lead, 2026-10-25; phase B closed, 2026-10-25; written in sprints b-3a, b-3). Crate-local decisions (domain code `CLI`).
Repo-level context: [`../architecture.md`](../architecture.md) (ADR-BDC-0009
puts the crate in the Boundaries table). Requirements:
[`requirements.md`](requirements.md). Contract: [`contract.md`](contract.md).
Created by sprint b-3a.

`bd-cache-cli` holds the binaries `bd-cache` and `bdc` and the `fake-bd` test
harness. Sprint b-3a shipped the skeleton; sprint b-3 adds the commands over
`bd-cache-api`.

| Module / target | Contents |
|---|---|
| `lib` | `run(argv, env, invoker, clock) -> (i32, String)`, `run_with(…, Stdout)`, `run_process()`, `NAME`, `CONTRACT_VERSION`, `EXIT_USAGE`, `EXIT_ERROR`; dispatch: `--help`, `--version`, unserved operations, clap, request, command, render; the caught panic |
| `args` | The one table of commands (`CommandSpec`, `ArgSpec`, `GLOBALS`), the clap tree built from it, the word pre-scan |
| `request` | argv matches to the JSON request at each argument's member path; `--input FILE\|-` |
| `config` | flag > env > TOML > default, the `bd` and legacy-file rules, `metadata.json` from `$BEADS_DIR` |
| `commands` | decode, open (`compose_with_config`), `execute`; `beads`, `manage`, `scopes`, `schedule`, `cron`, `tick` and `sync` hold their rows (and `beads` the unserved operations); the front-end verbs run over `bd-cache-sync` (`cron` runs `cache cron run`); `signal` takes over SIGTERM / SIGINT / SIGHUP (ADR-CLI-0005) |
| `render` | `json`: the sc-command envelope; `text`: `--format text` |
| `help` | `--help` as `{command, synopsis, arguments}` or text |
| `log` | the stderr `tracing` subscriber and the level rule |
| `scenario` (feature `fake-bd`) | `Scenario`, `Faults`, `RefuseWrite`, `serve`: the scenario file and one `fake-bd` invocation |
| `bin/bd-cache`, `bin/bdc` | `fn main() -> ExitCode { run_process() }`, identical |
| `bin/fake-bd` (feature `fake-bd`) | reads `$FAKE_BD_SCENARIO`, calls `serve`, prints, exits |
| `bin/fake-python` (feature `fake-bd`) | a stand-in interpreter for the hook and the Python row (sprint b-8) |
| `tests/support` | `TestRepo` (temp repo with `.beads/metadata.json` and a scenario), `parse_envelope`, process and in-process `BdCli` constructors |

## Phase E record register

The preceding implementation context is reference material for the pre-Phase E code. Its ADR records have been removed. The replacement [Phase E record set](../records/) governs the new application.

## CLI harness scenario example

This example documents the scenario format used by the existing CLI test harness. The harness test parses it directly.

```json
{
  "now": "2026-10-23T10:00:00Z",
  "rows": [
    {"id": "b-1", "title": "b-1", "status": "open", "priority": 2,
     "issue_type": "task", "labels": ["phase-x"],
     "created_at": "2026-10-23T09:00:00Z", "updated_at": "2026-10-23T09:00:00Z"},
    {"id": "b-2", "title": "b-2", "status": "open", "priority": 2,
     "issue_type": "task", "labels": ["phase-x"],
     "created_at": "2026-10-23T09:00:00Z", "updated_at": "2026-10-23T09:00:00Z"}
  ],
  "blocked": {"b-2": ["b-1"]},
  "faults": {"slow_ms": 500}
}
```
