# bd-cache write path (`write`, `drain`)

Status: approved (lead ruling, bc-lead, 2026-10-24, rulings R1-R4 on sprint
a-5; written by sprint a-5). Crate-local requirements
and decisions (domain code `CORE`) for the write path, indexed from
[`architecture.md`](architecture.md). They refine the repo-level ids in
[`../requirements.md`](../requirements.md) and
[`../architecture.md`](../architecture.md) and use the a-1 helpers
(REQ-CORE-0001..0004, ADR-CORE-0001, 0002). Code: `crates/bd-cache/src/write.rs`,
`crates/bd-cache/src/drain.rs`. Tests: `crates/bd-cache/tests/write_*.rs`,
`crates/bd-cache/tests/drain_*.rs`.

## Phase E record register

The preceding implementation context is reference material for the pre-Phase E code. Its record sections have been removed. The replacement [Phase E record set](../records/) governs the new application.
