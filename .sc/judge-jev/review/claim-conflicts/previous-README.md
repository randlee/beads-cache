# Phase E record evidence

The active corpus contains 37 Raptor records: 27 REQs, three NFRs and seven ADRs. `review/final-freeze.json` identifies the immutable imported index and definitions; `review/final-quality-summary.json` selects actual quality evidence and candidate acceptance. Phase acceptance and implementation compliance remain unclaimed.

The branch/scope batch contains fifteen fresh req-author candidates: ADR-1103/1105, NFR-1101/1102, REQ-1105/1106/1107/1108/1111/1120/1123 and new REQ-1124/1125/1126/1127 (all BDC IDs). The source separates cached operations from uncached forwarding, makes mounts database-and-branch specific, retains rows acquired by registered scopes, and specifies the bd-compatible client. REQ-1123 remains the offline-claim record; the new client is REQ-1125.

Every fresh candidate has three actual identical-input quality runs. The owner also changed the shared `/v0 write` definition to admitted cached writes, requiring fresh context checks for unchanged REQ-1121. Two fresh candidates, REQ-1105 and REQ-1111, received superseding three-run checks after the owner selected the existing shared Dolt branch definition. Byte-identical registered-scope definitions were consolidated without changing consumer context. Twenty-one unchanged objects and term/text contexts retain their frozen quality gates.

| Evidence | Purpose |
| --- | --- |
| `review/final-freeze.json` | Current immutable index/definition graph and hashes |
| `review/final-quality-summary.json` | Selected quality runs, gates, review lineage and acceptance for all 37 records |
| `review/final-quality-table.md` | Quality results and current review coverage |
| `accepted.jsonl` | Append-only acceptance events; latest event per ID is current |
| `definitions.ttl` | Active graph, identical to frozen graph |
| `review/branch-scopes/rulings.json` | Source corrections, concern splits, findings and owner authorizations |
| `review/branch-scopes/freeze-v3.py` | Imports/contexts/private run identity verification and canonical definition assembly |
| `review/branch-scopes/package.py` | One-time offline acceptance packaging; do not run historical helpers |
| `review/branch-scopes/<ID>/cross-record-review.json` | Final whole-corpus coverage, findings/resolutions, raw comparison paths and unchanged-pair proof |
| `review/branch-scopes/v1-v2-delta.json`, `v2-v3-delta.json` | Versioned changes and exact unchanged object/context proofs |
| `review/branch-scopes/canonical-context-r*.json` | Actual final-context runs for REQ-1105/1111 |
| `review/branch-scopes/context-r*.json` | Actual cached-write context refresh; only unchanged REQ-1121 selected from these runs |
| `author/<ID>/rewrite-branch-scopes*/` | Supplied scaffold, source, archived original, fresh candidate, private definitions and actual quality evidence |
| `review/branch-scopes/previous-*` | Prior 33-record freeze, quality summary and evidence guide |
| `review/r3/`, `review/owner-design-final/`, `review/d4-d6/`, `batches/` | Historical reviews and quality lineage |

Review covers every pair touching a fresh candidate or changed definition consumer. Reviewers read whole imported records and attached term bodies; crosscheck probabilities are leads, not findings. Fifteen candidates and REQ-1121 each have all 36 peers covered. Initial whole-corpus comparisons remain immutable; final live deltas replace changed peers only after exact object/context equality is proved for carried pairs. Unchanged-to-unchanged pairs retain prior evidence.

Cross-review corrected validation/error precedence, cached-only file lifecycle, absent-row claim refusal, transport-specific forwarding and stale ADR latency context. Source intake blockers and failed REQ-1107/REQ-1106 joined-list candidates are retained; sources were clarified before fresh authoring. No candidate was edited or selected to raise confidence. The superseded REQ-1126 v2/v3 and earlier REQ-1106/1125 passes remain historical, not selected. The final capability/client source includes 28 cached tokens, a filtered upstream union, and bd-compatible preflight refusal after permitted discovery. A pinned source trace and independent SHA256/blob/line verification accompany the resolved capability gap.

Raptor uses `.raptor/sources.toml` and `docs/records/*.md`. Validation and definition doctor report no errors or warnings; SQLite round-trip preserves all 30 REQ/NFR and seven ADR objects. Product boundary lint runs without widening its existing planning-provenance exclusion. No Rust implementation changes are included.

```sh
RAPTOR=/absolute/path/to/raptor
"$RAPTOR/.venv/bin/python" "$RAPTOR/scripts/extract.py" --project-root . --output .sc/judge-jev/review/reproduced-index.json
uv run --script .codex/skills/judge-jev/scripts/jev_judge.py validate --index .sc/judge-jev/review/reproduced-index.json
uv run --script .codex/skills/judge-jev/scripts/jev_judge.py doctor --index .sc/judge-jev/review/reproduced-index.json --repository-root .
```

Fresh imports change generation timestamps; compare imported objects with the frozen index. Accepted unchanged records must not receive redundant live quality calls. Packaging appends acceptance events and runs once for this batch.
