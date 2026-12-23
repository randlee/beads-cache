# Phase E record evidence

The active corpus contains 38 Raptor records: 28 REQs, three NFRs and seven ADRs. `review/final-freeze.json` identifies the immutable index and definitions; `review/final-quality-summary.json` selects quality and candidate acceptance evidence. Candidate acceptance does not claim phase acceptance or implementation compliance.

The lost-claim batch freshly rewrites REQ-BDC-1112 and REQ-BDC-1123 and adds REQ-BDC-1128. An admitted offline claim still succeeds locally. If bd later refuses the queued claim while the issue exists, the cache records a full conflict, keeps the local claim, runs the configured conflict hook and leaves the outbox entry in conflict. A deletion-related 404 is outside that conflict: its entry becomes resolved before local deletion subject to pending-work/open-conflict guards. Conflict resolution and no-resend remain owned by REQ-BDC-1122 and REQ-BDC-1109.

Each fresh candidate has three actual identical-input quality runs. The owner also approved an exact shared conflict definition covering existing-issue claim refusals; nine otherwise unchanged consumers received three fresh context checks. All gating medians pass without borderline answers. Twenty-six unchanged objects and attached term/text contexts retain their frozen gates.

| Evidence | Purpose |
| --- | --- |
| `review/final-freeze.json` | Current immutable import/definition graph and hashes |
| `review/final-quality-summary.json` | Selected quality gates, raw runs, candidate acceptance and review lineage for all 38 records |
| `review/final-quality-table.md` | Human-readable quality results |
| `accepted.jsonl` | Append-only acceptance events; latest event per ID is current |
| `definitions.ttl` | Active graph, identical to the final frozen graph |
| `review/claim-conflicts/rulings.json` | Owner source corrections, concern divisions and retention-gap resolution |
| `review/claim-conflicts/definition-ruling.json` | Exact owner-authorized generic conflict body |
| `review/claim-conflicts/freeze-v2.py` | Verifies fresh imports, actual run identities, private/final contexts and the nine changed consumers |
| `review/claim-conflicts/package.py` | One-time offline selection/acceptance packaging; do not rerun historical helpers |
| `review/claim-conflicts/<ID>/cross-record-review.json` | Final 37-peer scope, pair readings, source coverage, findings/resolutions, raw comparisons and version lineage |
| `review/claim-conflicts/context-r*.json` | Three actual context runs for the nine unchanged consumers |
| `review/claim-conflicts/v1-v2-delta.json` | Only REQ-1112 changes after initial review; other 37 object/context pairs remain exact |
| `author/REQ-BDC-1112/rewrite-claim-conflicts-v2/` | Selected four-duty REQ-1112 candidate and quality evidence |
| `author/REQ-BDC-1123/rewrite-claim-conflicts/`, `author/REQ-BDC-1128/rewrite-claim-conflicts/` | Selected source briefs, rendered scaffolds, provider snapshots and actual quality evidence |
| `review/claim-conflicts/plan-record-reference-check.json` | Targeted C10 existence check: REQ-1128 resolves in E2.2, E2.3 and E2.4; not a full planning-checker claim |
| `review/claim-conflicts/previous-*` | Prior 37-record freeze, quality summary and evidence guide |
| `review/branch-scopes/`, `review/r3/`, older reviews and `batches/` | Historical quality and whole-corpus review lineage |

The first REQ-1112 candidate passed quality, but cross-review found a genuine source gap: the delivery record assigned retention of the conflicted outbox entry to REQ-1112, while REQ-1112 retained only conflict versions. The owner added a fourth duty. A fresh req-author candidate from that corrected brief replaced the earlier candidate; its passed runs and blocked review remain historical evidence. No scores, thresholds, questions or verdict rules were changed.

All 12 affected records have complete review against every other record. Reviewers read whole Raptor objects and attached term bodies; crosscheck probabilities are leads. Original full-corpus comparisons are preserved, with actual final peer deltas and exact object/context proofs for carried pairs. Unchanged-to-unchanged pairs retain prior evidence.

Raptor imports have zero issues. The final definition doctor reports zero errors and warnings; isolated author-root source-path warnings remain in their original raw doctor results. SQLite round-trip preserves all 31 REQ/NFR and seven ADR objects. Product boundary lint runs. The records remain under `docs/records/` and use `.raptor/sources.toml`. No Rust implementation changes are included.

```sh
RAPTOR=/absolute/path/to/raptor
"$RAPTOR/.venv/bin/python" "$RAPTOR/scripts/extract.py" --project-root . --output .sc/judge-jev/review/reproduced-index.json
uv run --script .codex/skills/judge-jev/scripts/jev_judge.py validate --index .sc/judge-jev/review/reproduced-index.json
uv run --script .codex/skills/judge-jev/scripts/jev_judge.py doctor --index .sc/judge-jev/review/reproduced-index.json --repository-root .
```

A new import changes the timestamp; compare imported objects with the frozen index. Accepted unchanged records must not receive redundant live quality calls. Packaging appends acceptance events and runs once per batch.
