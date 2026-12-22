# Phase E record evidence

The active corpus contains 32 Raptor records: 22 REQs, three NFRs and seven ADRs. All 32 selected quality gates have three `yes` verdicts and no borderline gating median. Cross-record review is complete for 31 candidates. **REQ-BDC-1111 is unchanged and held by the owner pending decision D7 (bdc-49h.16). The phase is not accepted.** Its `Approved` header is source metadata, not a completed review.

Start with these files:

| Evidence | Purpose |
| --- | --- |
| `review/final-freeze.json` | Authoritative immutable index and definition graph, hashes and hold |
| `review/final-quality-summary.json` | Selected final-context gate and three raw runs for each record |
| `review/final-quality-table.md` | Human-readable quality results |
| `accepted.jsonl` | 31 frozen candidate acceptances; excludes 1111; phase remains unaccepted |
| `definitions.ttl` | Active shared definitions; identical to frozen definitions v3 |
| `author/<ID>/cross-record-review.json` | Whole-record/manual review, 31 peers, model evidence and resolved findings |
| `author/<ID>/input*.json` | Exact supplied brief and author inputs |
| `batches/batch-*/` | Batch summaries, comparison tables and source-revision history |
| `batches/legacy-retirement-manifest.json` | 274 legacy sections retired across 24 files |
| `review/validate-final.json`, `review/doctor-final.json` | Offline schema/definition checks, no errors or warnings |

Each candidate was rendered by req-author using sc-compose and Raptor's template. Failed candidates and their actual Jev reasons remain under the author directory. Corrected owner briefs led to fresh candidates; failed records were not polished to pass. Run artifacts from rejected or superseded candidates are historical evidence, not the selected results.

## Final quality selection

The selected private three-run gates are in `batches/latest-quality-manifest.json`. Definition consolidation changed the actual supplied term/text context of eleven current records. Ten use the three actual global-context runs `review/definition-context-r{1,2,3}.json`; 1121 uses `review/definition-admission-r{1,2,3}.json`. Other current candidates retain their private gates because their supplied term/text context is unchanged.

The admission runs also rejected an earlier 1108 with three `no` verdicts. That candidate and its failure are retained. The owner supplied corrected brief a1e8346 with three separate duties. Fresh 1108 uses `author/REQ-BDC-1108/gate-admitted.json` and three `admitted-r*.json` runs, scoring 0.96. It already used the final admitted-write context, so no redundant rejudgment was needed. Never select its historical passing gate over the failed admission result.

`review/final-quality-summary.json` overlays these actual-context results and is the final selection authority. `batches/finalize_evidence.py` assembles it offline, verifies file hashes, successful three-run gates, frozen review hashes and 31 peers, and excludes held 1111 from acceptance.

## Review lineage and resolved findings

The initial full-corpus crosschecks were extended as corrected briefs and new records arrived. The final index v2 differs from index v1 only in 1108. All five batch reviewers refreshed that peer; the 1108 reviewer compared the complete fresh candidate against all 31 peers. Prior proof remains for unchanged objects. Final definitions v3 changes bindings/provenance from the reviewed v2 export, with identical term/text arrays for all 32 consumers.

| Finding | Resolution |
| --- | --- |
| Rejected/unimplemented requests versus local-write duties | Owner defined an admitted `/v0 write`; 400/404/409 requests commit and enqueue nothing. Fresh 1108 splits its three duties. |
| Crash recovery versus terminal-state no-resend | Fresh NFR-1102 preserves local writes and outbox state and resumes under 1109's delivery rules. |
| Missing creation of outbox after-edges | Owner added REQ-1121, including same-transaction edges to referenced pending local creates. |
| Resolved conflicts permanently blocking later writes | Owner supplied resolved state, revised 1109/1112 and added REQ-1122 for resolution and future expected revision. |
| Awaiting-only glossary excluded retained terminal entries | Owner approved definitions covering each stored write and its current delivery/resolution state. |
| Pull membership lacked the positive acquisition duty | Corrected 1111 brief exists, but authoring and acceptance remain held pending D7; this gap is unresolved. |

See the per-record review objects for exact clauses, owner message IDs, model leads and dispositions. Relation probabilities are review leads, not automatic conflict classifications. Quality does not imply implementation compliance.

## Reproduction

Raptor checkout used: `integration/judge-jev` at `49227cc5b253bb7d0b7458c770c2b02612bcee0d`. Judge-jev version: 0.12.14. Imports use `.raptor/sources.toml` and read only `docs/records/*.md`.

```sh
RAPTOR=/absolute/path/to/raptor
"$RAPTOR/.venv/bin/python" "$RAPTOR/scripts/extract.py" --project-root . --output .sc/judge-jev/review/reproduced-index.json
uv run --script .codex/skills/judge-jev/scripts/jev_judge.py validate --index .sc/judge-jev/review/reproduced-index.json
uv run --script .codex/skills/judge-jev/scripts/jev_judge.py doctor --index .sc/judge-jev/review/reproduced-index.json --repository-root .
python3 .sc/judge-jev/batches/finalize_evidence.py
```

A fresh import has a new generation timestamp; compare imported objects, not whole-file hashes, with the frozen index. Do not rerun live quality for accepted unchanged records. No product code or tests changed in this records-only work.
