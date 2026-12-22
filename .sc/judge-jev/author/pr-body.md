Phase E replaces the existing product with a generated sc-runtime 0.7 application serving the pinned bd HTTP API. This draft introduces five `Proposed` requirements from ANC-E01, E05, E06, E07 and E13 (with E16 clarifying retry refusal handling). No product code changes.

The phase plan explicitly retires the legacy REQ/NFR/ADR corpus. The replacement inventory therefore names only `docs/records/requirements.md` and the future `docs/records/architecture.md`. Legacy files are untouched, excluded by that plan decision, and remain scheduled for cutover; they were not omitted to improve scores. No new ADR is needed for these five drafts.

Plan approval and the phase architect’s review against plan §5 are still pending. Stop scope is these five records; no phase workflow or beads were created. This PR must remain draft and must not be merged.

| Record | Anchor | Jev verdicts | Lowest gate median | Borderline |
| --- | --- | --- | --- | --- |
| REQ-BDC-1101 | ANC-E01 | yes / yes / yes | 0.94 | no |
| REQ-BDC-1102 | ANC-E05 | yes / yes / yes | 0.98 | no |
| REQ-BDC-1103 | ANC-E06 | yes / yes / yes | 0.96 | no |
| REQ-BDC-1104 | ANC-E07 | yes / yes / yes | 0.97 | no |
| REQ-BDC-1105 | ANC-E13 + ANC-E16 | yes / yes / yes | 0.94 | no |

Validation: pinned Raptor imports all five records with zero diagnostics; judge-jev `validate` passes; `doctor` reports zero errors/warnings; the product boundary lint passes. Whitespace validation preserves the rendered template’s Markdown hard line breaks. No build or runtime tests are applicable to this records-only change.

Cross-record review covered every other record for each candidate (20 directed record comparisons), with `--against-all --split`, full imported text and attached definitions; no unresolved conflict, overlap or gap remains within the five-record assignment. The affected 1105 comparisons were refreshed after its source correction.

| Candidate | Compared record | Shared concern | Finding | Imported-clause evidence | Resolution/status |
| --- | --- | --- | --- | --- | --- |
| REQ-BDC-1101 | REQ-BDC-1102 | Transport | none | 1101 s2: sc-runtime layers; 1102 s1: pinned wire API | Resolved: Framework and wire contract are distinct. |
| REQ-BDC-1101 | REQ-BDC-1103 | Daemon operations | none | 1101 s2: framework layers; 1103 s1–2: MVP/404 | Resolved: Operation boundary refines transport use. |
| REQ-BDC-1101 | REQ-BDC-1104 | CLI/runtime ownership | none | 1101 s2: local layers; 1104 s1–2: command ownership | Resolved: Stock bd client remains outside local runtime layers. |
| REQ-BDC-1101 | REQ-BDC-1105 | Storage/runtime | none | 1101 s2: framework storage; 1105 s1–4: local/outbox semantics | Resolved: sc-runtime storage can satisfy outbox semantics. |
| REQ-BDC-1102 | REQ-BDC-1103 | Pinned HTTP operations | none | 1102 s1/s3: conformance/capabilities; 1103 s1–2: served set/404 | Resolved: Wire contract and operation set are compatible refinements. |
| REQ-BDC-1102 | REQ-BDC-1104 | Stock bd client | none | 1102 s2: connect support; 1104 s2: client command ownership | Resolved: Server supports client; CLI ownership is separate. |
| REQ-BDC-1102 | REQ-BDC-1105 | HTTP writes | none | 1102 s1: wire contract; 1105 s2: local completion | Resolved: Wire shape and local completion semantics differ in concern. |
| REQ-BDC-1103 | REQ-BDC-1104 | bd operations | none | 1103 s1–2: supported server subset; 1104 s2: stock client | Resolved: Client ownership does not add unsupported operations. |
| REQ-BDC-1103 | REQ-BDC-1105 | Supported writes | none | 1103 s1: MVP operations; 1105 s1–4: local delivery semantics | Resolved: Write lifecycle refines supported operations. |
| REQ-BDC-1104 | REQ-BDC-1105 | Write invocation | none | 1104 s2: stock bd invocation; 1105 s1–4: daemon writes | Resolved: CLI ownership and daemon write lifecycle are distinct. |

Source review resolved one ambiguity before acceptance: ANC-E13’s retry promise is read with ANC-E16 and plan §3.3. Automatic retries apply to unavailable deferrals and stop on acceptance, refusal or precondition failure; refused writes stay stored for resolution. Pending locally created references impose prerequisite Create edges and per-issue commit ordering. The original wording/runs and explicit source clarification are retained.

Full conflict lifecycle, permanent `not_found` classification, blocked-outbox inspection, and the rest of Phase E remain later records. These five drafts do not claim full phase coverage.

Evidence: `.sc/judge-jev/README.md`, `review/summary.json`, `accepted.jsonl`, and per-record `author/REQ-BDC-11xx/cross-record-review.json`. Raw runs, gate results, final import, definitions and source snapshots are included.
