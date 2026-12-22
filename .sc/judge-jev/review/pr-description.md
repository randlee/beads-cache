Replace the retired pre-Phase-E record corpus with 32 one-record-per-file records authored from the locked Phase E briefs using req-author, sc-compose and Raptor. Retire 274 legacy record sections across 24 files, retaining architecture introductions and boundary tables needed by existing checks. Product code is unchanged.

**Draft: REQ-BDC-1111 remains unchanged and unaccepted pending owner decision D7 (bdc-49h.16). Batch 2 and parent bdc-49h.4 remain open. This phase is not ready to land.** The candidate’s Approved header comes from its brief; it does not resolve the hold. PR #144 is left untouched.

Every selected quality result has three yes verdicts; all gating medians exceed 0.55 and none are borderline. Thirty-one candidate reviews cover all 31 peers, including whole records, definitions, source clauses and per-statement model leads. Held 1111 has no new authoring or held-A model calls. Historical failures and corrected owner briefs are preserved alongside the selected results.

| Record | Three verdicts | Lowest gating median | Review |
| --- | --- | ---: | --- |
| ADR-BDC-1101 | yes / yes / yes | 0.98 | 31 peers; complete |
| ADR-BDC-1102 | yes / yes / yes | 0.89 | 31 peers; complete |
| ADR-BDC-1103 | yes / yes / yes | 0.68 | 31 peers; complete |
| ADR-BDC-1104 | yes / yes / yes | 0.82 | 31 peers; complete |
| ADR-BDC-1105 | yes / yes / yes | 0.74 | 31 peers; complete |
| ADR-BDC-1106 | yes / yes / yes | 1.00 | 31 peers; complete |
| ADR-BDC-1107 | yes / yes / yes | 0.94 | 31 peers; complete |
| NFR-BDC-1101 | yes / yes / yes | 0.89 | 31 peers; complete |
| NFR-BDC-1102 | yes / yes / yes | 0.98 | 31 peers; complete |
| NFR-BDC-1103 | yes / yes / yes | 0.91 | 31 peers; complete |
| REQ-BDC-1101 | yes / yes / yes | 1.00 | 31 peers; complete |
| REQ-BDC-1102 | yes / yes / yes | 0.92 | 31 peers; complete |
| REQ-BDC-1103 | yes / yes / yes | 0.98 | 31 peers; complete |
| REQ-BDC-1104 | yes / yes / yes | 0.96 | 31 peers; complete |
| REQ-BDC-1105 | yes / yes / yes | 0.94 | 31 peers; complete |
| REQ-BDC-1106 | yes / yes / yes | 0.98 | 31 peers; complete |
| REQ-BDC-1107 | yes / yes / yes | 0.98 | 31 peers; complete |
| REQ-BDC-1108 | yes / yes / yes | 0.96 | 31 peers; complete |
| REQ-BDC-1109 | yes / yes / yes | 0.97 | 31 peers; complete |
| REQ-BDC-1110 | yes / yes / yes | 0.97 | 31 peers; complete |
| REQ-BDC-1111 | yes / yes / yes | 0.92 | held D7 |
| REQ-BDC-1112 | yes / yes / yes | 0.86 | 31 peers; complete |
| REQ-BDC-1113 | yes / yes / yes | 0.92 | 31 peers; complete |
| REQ-BDC-1114 | yes / yes / yes | 0.97 | 31 peers; complete |
| REQ-BDC-1115 | yes / yes / yes | 0.98 | 31 peers; complete |
| REQ-BDC-1116 | yes / yes / yes | 1.00 | 31 peers; complete |
| REQ-BDC-1117 | yes / yes / yes | 0.66 | 31 peers; complete |
| REQ-BDC-1118 | yes / yes / yes | 0.98 | 31 peers; complete |
| REQ-BDC-1119 | yes / yes / yes | 0.98 | 31 peers; complete |
| REQ-BDC-1120 | yes / yes / yes | 0.82 | 31 peers; complete |
| REQ-BDC-1121 | yes / yes / yes | 0.97 | 31 peers; complete |
| REQ-BDC-1122 | yes / yes / yes | 0.98 | 31 peers; complete |

Cross-record findings and dispositions:

| Kind | Records/concern | Disposition |
| --- | --- | --- |
| Conflict | 1105/1106 rejection boundary versus 1108 writes | Owner-defined admitted write excludes 400/404/409 requests; fresh 1108 has three separate duties. Resolved. |
| Conflict | NFR-1102 restart delivery versus 1109 terminal entries | Corrected crash-state brief; fresh NFR preserves writes/state and resumes under 1109. Resolved. |
| Gap | 1108/1109 after-edge creation | Owner added 1121 for same-transaction after-edges to referenced pending local Creates. Resolved. |
| Conflict | 1109/1112 queue barrier after conflict resolution | Owner added resolved state and 1122, with revised 1109/1112. Resolved. |
| Definition | Stored outbox entries incorrectly limited to awaiting delivery | Owner approved stored-write/current-state definitions, including retained terminal states. Resolved. |
| Gap | 1111 positive pull acquisition and local membership | Corrected source brief exists; held for D7. Unresolved; excluded from acceptance. |

Evidence entry point: [.sc/judge-jev/README.md](https://github.com/randlee/beads-cache/blob/docs/phase-e-records/.sc/judge-jev/README.md). The final quality summary selects actual final-context runs rather than earlier higher scores. The failed old 1108 admission gate is preserved and is not counted as a pass. Final frozen index v2 and definitions v3 are pinned in final-freeze.json; final reviews include the fresh 1108 delta. accepted.jsonl freezes only the 31 completed candidates.

Validation: fresh Raptor import has 32 records in 32 files with zero issues, matching every frozen imported record object; judge-jev validate passes; doctor reports zero errors/warnings; product boundary lint passes. Staged whitespace check permits the Raptor templates’ Markdown hard breaks and generated evidence end blanks. No source code or tests changed; CI is pending.

-- bcs@beads-cache
