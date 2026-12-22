# Phase E initial record evidence

These are Proposed record drafts, not approval of the Phase E plan or implementation. The five-record replacement corpus was explicitly authorized after the legacy corpus probe failed; see author/scope.json. Legacy record files are untouched and scheduled for replacement by the phase plan.

- judge-jev: repository installation 0.12.14.
- Raptor: randlee/raptor at 8ce2be8363318be2f7c2e2b79d1f646399cab2fd.
- `review/summary.json`: final results and evidence paths.
- `review/final-index.json`: fresh final import, five records, zero diagnostics.
- `accepted.jsonl`: frozen draft text and deciding runs; records remain Proposed.
- `author/<id>/`: rendered scaffold, authored record, source checks, raw deciding runs, gate, crosscheck and manual review evidence. Earlier 1105 runs and the resolved source ambiguity are retained.
- `author/phase-e-intent.md`: source snapshot; `author/REQ-BDC-1105/source-plan-3.3.md` and source-clarification.json carry ordering and retry clarification.

All five records have three yes verdicts, no borderline gating answers, and complete review against all four peers. Initial and refreshed comparison evidence is retained, including the resolved source retry ambiguity. This initial set does not claim complete Phase E coverage; conflict lifecycle, permanent-error classification and blocked-outbox inspection remain later record scope.

Rebuild the import from the repository root:

```sh
R=/path/to/pinned/raptor
"$R/.venv/bin/python" "$R/scripts/extract.py" --project-root . --output .sc/judge-jev/review/rebuilt-index.json
uv run -q --script .codex/skills/judge-jev/scripts/jev_judge.py validate --index .sc/judge-jev/review/rebuilt-index.json
uv run -q --script .codex/skills/judge-jev/scripts/jev_judge.py doctor --index .sc/judge-jev/review/rebuilt-index.json
```

Do not rejudge frozen text unless it changes. Run `jev_gate.py` over the retained three deciding raw results to reproduce the offline gate. Generated Markdown intentionally uses the Raptor template's two-space hard line breaks in metadata.
