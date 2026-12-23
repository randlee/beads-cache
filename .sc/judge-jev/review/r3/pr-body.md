The Phase E records now state the owner's clarified behavior: healthz/context skip project-header enforcement, IDs become fixed once bd accepts a create, cache membership includes offline readiness context and pending work, create collisions have no base row (hook input is null), and later guarded writes chain confirmed revisions after resolution.

Seven records were rewritten from scratch through req-author: ADR-BDC-1104 and REQ-BDC-1105, 1110, 1111, 1112, 1113 and 1122. D7 is decided and the former REQ-1111 hold is removed. This PR changes records and their evidence; phase acceptance and implementation compliance are not claimed.

Each changed record has three actual identical-input quality runs with three yes verdicts and no borderline median. Lowest medians: ADR-1104 0.82; REQ-1105 0.88; 1110 0.97; 1111 0.94; 1112 0.96; 1113 0.96; 1122 0.98. The other 26 objects and supplied term/text contexts are unchanged and retain their frozen gates. The blocked first 1105 draft and its diagnostic remain preserved; its replacement followed an architect source clarification, with no confidence tuning.

Cross-record review compares each changed record against all 32 peers, reading complete Raptor objects and attached definitions. Original comparisons are preserved, with new live comparisons for the two peers added during review. Every changed pair has current coverage; prior proof covers unchanged pairs.

| Candidate / peer | Finding | Resolution |
| --- | --- | --- |
| REQ-1112 / ADR-1104 | General three-row wording conflicted with absent base on creates | Architect ruling: never fabricate a base; ADR rewritten with the create exception and conditional storage cost |
| REQ-1112 / REQ-1113 | Hook row list implied a base even for creates | Architect ruling: hook receives base = null; hook record rewritten |
| REQ-1122 / REQ-1112, REQ-1123 | Universal rebase wording covered writes without expected revisions | Architect clarified guarded Update/Close/Reopen only; unguarded entries stay unchanged |
| REQ-1111 / locked ANC-013 | Original scope-only retention excluded pending work and readiness context | Owner locked ANC-013 v2 and D7(a); new record follows that source |
| All seven / remaining peers | No unresolved conflict, unclear overlap or source gap | Full peer manifests and rulings under `.sc/judge-jev/review/r3/` |

Validation: Raptor imports 33 records with zero issues; judge-jev validator and definitions doctor report no errors or warnings; all 33 normative objects survive the Raptor SQLite round-trip unchanged; boundary lint passes. The final selection and append-only acceptance events are under `.sc/judge-jev/review/final-*` and `accepted.jsonl`.
