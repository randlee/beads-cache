# Phase E record evidence

The active corpus contains 33 Raptor records: 23 REQs, three NFRs and seven ADRs. All 33 selected quality gates have three `yes` verdicts and no borderline gating median. Cross-record review covers 32 nonheld candidates against all 32 peers. **REQ-BDC-1111 is unchanged and held by the owner pending decision D7 (bdc-49h.16). The phase is not accepted.** Its `Approved` header is source metadata, not a completed review.

The owner-design update is based on `plan/phase-e` through 48aad7b. It includes nine source-authorized rewrites and new offline-claim record REQ-BDC-1123. REQ-BDC-1101 and ADR-BDC-1101 now require the owner's clean sc-runtime v0.7.1 baseline; the stale v0.7.0 hash was removed, and E0.1 records the exact commit at generation. REQ-BDC-1106 was restored byte-for-byte after the owner reverted its proposed health duty; it was not rewritten or rejudged. The architecture scenario example consumed by the CLI harness test was restored, and the unchanged focused test passes.

ANC-001's file still says v0.7.0. The explicit newer owner ruling controls the two records; source-file alignment is tracked separately in bdc-49h.17, assigned to the architect. Nothing here claims the locked anchor was edited.

Start with these files:

| Evidence | Purpose |
| --- | --- |
| `review/final-freeze.json` | Authoritative immutable index and definition graph, hashes and hold |
| `review/final-quality-summary.json` | Selected final-context gate and three raw runs for each record |
| `review/final-quality-table.md` | Human-readable quality results |
| `accepted.jsonl` | 32 frozen candidate acceptances; excludes 1111; phase remains unaccepted |
| `definitions.ttl` | Active shared definitions; identical to frozen 33-record definitions v4 |
| `author/<ID>/cross-record-review.json` | Historical initial-32 review and its model evidence; current reviews are below |
| `author/<ID>/input*.json` | Exact supplied brief and author inputs |
| `batches/batch-*/` | Batch summaries, comparison tables and source-revision history |
| `review/owner-design-final/<ID>/cross-record-review.json` | Current 33-record review, with full v1 proof and final 1112/1123 delta |
| `review/d4-d6/` | Owner-design briefs, preflight blockers, source rulings, integration scripts and definition-context verification |
| `batches/legacy-retirement-manifest.json` | 274 legacy sections retired across 24 files |
| `review/d4-d6/validate-runtime.json`, `review/d4-d6/doctor-runtime.json` | Current offline schema/definition checks, no errors or warnings |

Each candidate was rendered by req-author using sc-compose and Raptor's template. Failed candidates and their actual Jev reasons remain under the author directory. Corrected owner briefs led to fresh candidates; failed records were not polished to pass. Run artifacts from rejected or superseded candidates are historical evidence, not the selected results.

## Final quality selection

`review/final-quality-summary.json` selects the actual final-context gates. Ten current candidates have fresh source-authorized private gates. The owner's narrower conflict definition and shared neutral `monty-invoke` definition changed eight other supplied contexts: those consumers use `review/d4-d6/boundary-context-r{1,2,3}.json` and its gate. New 1112/1123 and both v0.7.1 records' private contexts match the final graph exactly. Definitions v3 corrects only the `monty-invoke` provenance path; v4 updates the two runtime-template consumers. The eight global-quality consumers' term/text arrays remain identical to their actual selected runs. All other consumers retain previously frozen gates. No scores were selected because they were higher than a newer result.

The initial 32-record private gates are preserved in `batches/latest-quality-manifest.json`. During that initial packaging, definition consolidation changed eleven supplied contexts: ten used the three global-context runs `review/definition-context-r{1,2,3}.json`; 1121 used `review/definition-admission-r{1,2,3}.json`. The current summary overlays later source-authorized rewrites and definition-context verification on that history.

The admission runs also rejected an earlier 1108 with three `no` verdicts. That candidate and its failure are retained. The owner supplied corrected brief a1e8346 with three separate duties. Fresh 1108 uses `author/REQ-BDC-1108/gate-admitted.json` and three `admitted-r*.json` runs, scoring 0.96. It already used the final admitted-write context, so no redundant rejudgment was needed. Never select its historical passing gate over the failed admission result.

`review/d4-d6/package_final.py` assembles the current summary offline, verifying file hashes, successful three-run gates, current review hashes and 32 peers, and excluding held 1111. `batches/finalize_evidence.py` is the historical initial-32 packaging helper and must not be run on the current corpus.

## Review lineage and resolved findings

The initial 32-record crosschecks and their 1108 refresh remain as historical proof. The later owner-design update ran a full fresh 33-record review, excluding held 1111 as an A. That review found missing queue-release, conflict-boundary and request-admission rules for offline claims, plus duplicate contextual definitions of `monty-invoke`. Owner corrections received fresh authoring and targeted reviews, preserving unchanged peer proof. The two later v0.7.1 records each received full peer reviews, with targeted incoming comparisons from unchanged candidates. Current immutable snapshots are `final-index-33-v3.json` and `final-definitions-33-v4.ttl`.

| Finding | Resolution |
| --- | --- |
| Rejected/unimplemented requests versus local-write duties | Owner defined an admitted `/v0 write`; 400/404/409 requests commit and enqueue nothing. Fresh 1108 splits its three duties. |
| Crash recovery versus terminal-state no-resend | Fresh NFR-1102 preserves local writes and outbox state and resumes under 1109's delivery rules. |
| Missing creation of outbox after-edges | Owner added REQ-1121, including same-transaction edges to referenced pending local creates. |
| Resolved conflicts permanently blocking later writes | Owner supplied resolved state, revised 1109/1112 and added REQ-1122 for resolution and future expected revision. |
| Awaiting-only glossary excluded retained terminal entries | Owner approved definitions covering each stored write and its current delivery/resolution state. |
| Offline claim refusal blocked later writes forever | Refusal now sets the claim entry to `resolved` and replaces the local issue row with bd's current row. |
| General conflict retention contradicted claim refusal | The owner defines a conflict by failed revision precondition, including `already_exists` creates. Claims carry no expected revision, so refusal is not a conflict. |
| Offline success could include a mismatched-project request | 1123 applies only to admitted claims after project and local validation. |
| Two contextual `monty-invoke` definitions | Owner supplied one shared body from sc-runtime v0.7.0's crate README; both consumer attachments use it. |
| Pull membership lacked the positive acquisition duty | Corrected 1111 brief exists, but authoring and acceptance remain held pending D7; this gap is unresolved. |

See the per-record review objects for exact clauses, owner message IDs, model leads and dispositions. Relation probabilities are review leads, not automatic conflict classifications. Quality does not imply implementation compliance.

## Reproduction

Raptor checkout used: `integration/judge-jev` at `49227cc5b253bb7d0b7458c770c2b02612bcee0d`. Judge-jev version: 0.12.14. Imports use `.raptor/sources.toml` and read only `docs/records/*.md`.

```sh
RAPTOR=/absolute/path/to/raptor
"$RAPTOR/.venv/bin/python" "$RAPTOR/scripts/extract.py" --project-root . --output .sc/judge-jev/review/reproduced-index.json
uv run --script .codex/skills/judge-jev/scripts/jev_judge.py validate --index .sc/judge-jev/review/reproduced-index.json
uv run --script .codex/skills/judge-jev/scripts/jev_judge.py doctor --index .sc/judge-jev/review/reproduced-index.json --repository-root .
python3 .sc/judge-jev/review/d4-d6/package_final.py
```

A fresh import has a new generation timestamp; compare imported objects, not whole-file hashes, with the frozen index. Do not rerun live quality for accepted unchanged records. No Rust implementation or Rust tests changed. The boundary lint and its regression tests classify docs/plans/** as planning provenance under the architect ruling, while docs/records/** and crates/** remain scanned. All 57 lint tests pass.
