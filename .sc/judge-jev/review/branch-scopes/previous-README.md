# Phase E record evidence

The active corpus contains 33 Raptor records: 23 REQs, three NFRs and seven ADRs. The authoritative selection and acceptance status are in `review/final-freeze.json` and `review/final-quality-summary.json`. Record quality and candidate acceptance do not imply phase acceptance or implementation compliance.

The post-R3 batch rewrites seven records from architect-supplied briefs: ADR-BDC-1104 and REQ-BDC-1105, 1110, 1111, 1112, 1113 and 1122. The source includes owner-locked ANC-013 v2 and D7(a), the health/context project-check exceptions, IDs fixed once bd accepts a create, absent base for create collisions (including hook input), and expected-revision chaining only for guarded entries. The R3 findings, authorizations and message IDs are preserved in `review/r3/rulings.json`.

Each rewrite has three actual identical-input quality runs. The first 1105 candidate failed a joined-duty gate and remains historical evidence; the architect clarified its source before a new req-author invocation. Candidates were never edited or selected to chase confidence. The other 26 record objects and their supplied term/text contexts are unchanged and keep their frozen quality gates.

| Evidence | Purpose |
| --- | --- |
| `review/final-freeze.json` | Current immutable Raptor index and definition graph with hashes |
| `review/final-quality-summary.json` | Selected gates, raw runs, acceptance and review lineage for all 33 records |
| `review/final-quality-table.md` | Human-readable quality results |
| `accepted.jsonl` | Append-only candidate acceptance events; latest entry for an ID supersedes its prior event |
| `definitions.ttl` | Active shared graph, identical to the current frozen graph |
| `review/r3/freeze.py` | Verifies all seven imported candidates, actual run identities and private/final definition contexts |
| `review/r3/package.py` | Packages completed reviews and selected quality evidence offline |
| `review/r3/<ID>/cross-record-review.json` | Current full-corpus review, including preserved original comparisons and final peer deltas where needed |
| `author/<ID>/rewrite-r3*/` | Exact inputs, supplied scaffold, fresh candidate, definitions and actual quality evidence |
| `review/r3/previous-quality-summary.json` | Prior selection, including the former D7 hold |
| `review/owner-design-final/`, `review/d4-d6/`, `batches/` | Historical full-corpus and targeted reviews, prior source rulings and quality lineage |
| `review/r3/previous-README.md` | Earlier evidence guide, retained as historical context |

The earlier D7 hold is superseded by the explicit owner ruling and ANC-013 v2. The seven current candidates are compared against every other record using `crosscheck --against-all --split`, supplemented by final comparisons if peers changed during review. Reviewers read complete imported records and attached definitions, and classify probabilities as leads rather than automatic findings. Unchanged-to-unchanged pairs retain their earlier review; every pair touching a rewritten record receives current coverage.

Raptor imports use `.raptor/sources.toml` and only `docs/records/*.md`. The SQLite round-trip stores 26 REQ/NFR rows and seven ADR rows. Validator and definition doctor must report no errors; the boundary lint also runs. No Rust implementation changes are part of this record batch.

```sh
RAPTOR=/absolute/path/to/raptor
"$RAPTOR/.venv/bin/python" "$RAPTOR/scripts/extract.py" --project-root . --output .sc/judge-jev/review/reproduced-index.json
uv run --script .codex/skills/judge-jev/scripts/jev_judge.py validate --index .sc/judge-jev/review/reproduced-index.json
uv run --script .codex/skills/judge-jev/scripts/jev_judge.py doctor --index .sc/judge-jev/review/reproduced-index.json --repository-root .
```

A fresh import changes the generation timestamp; compare imported objects with the frozen index. Accepted unchanged records must not receive redundant live quality calls. Historical packaging helpers must not be run against the current selection. `review/r3/package.py` appends acceptance events and is intended to run once for this batch.
