Replace the retired pre-Phase-E corpus with 33 Raptor-compatible records following the locked anchors and owner decisions. This update includes eleven source-authorized rewrites and new REQ-BDC-1123 for offline claims. REQ-BDC-1106 now advertises project.enforce for the existing project-ID validation. Its earlier separate health duty was reverted because REQ-BDC-1104 already covers health through the bd spec.

**Draft: REQ-BDC-1111 remains unchanged and unaccepted pending D7 (bdc-49h.16). Batch 2 and parent bdc-49h.4 remain open. This phase is not ready to land.** Its Approved header is source metadata. PR #144 remains untouched. ANC-001 still names v0.7.0; the newer explicit owner ruling controls the records, and anchor-file alignment is assigned to the architect in bdc-49h.17 before the planning gate.

The rewrites cover the clean sc-runtime v0.7.1 scaffold (1101), omitted is_blocked storage (1103), bd-compatible project mismatch code/reason (1105), project.enforce capability advertisement (1106), project.enforce capability advertisement (1106), failed-precondition conflict boundaries (1112), configured conflict jobs (1113), Backend::list_page (1115), SQLite idle close/reopen (1120), the deferred size estimate (ADR1101), rejected Monty-for-bd transport (ADR1105), and consumer extension jobs (ADR1107). An admitted offline claim succeeds locally; a later bd refusal resolves its outbox entry and immediately replaces the local row with bd's current row. Claims carry no expected revision and do not create conflicts.

Every selected quality gate has three yes verdicts and no borderline gating median. The full 33-record review covers every nonheld candidate against all 32 peers (1,024 peer rows). After owner corrections, fresh 1112/1123 were reviewed against all peers; other candidates received targeted comparisons to those two changes. Shared-definition changes were verified with three actual quality runs for all eight affected consumers. Earlier failures, preflight blockers and source corrections remain committed; no record was polished to pass.

| Record | Three verdicts | Lowest gating median | Review |
| --- | --- | ---: | --- |
| ADR-BDC-1101 | yes / yes / yes | 0.97 | 32 peers; complete |
| ADR-BDC-1102 | yes / yes / yes | 0.89 | 32 peers; complete |
| ADR-BDC-1103 | yes / yes / yes | 0.73 | 32 peers; complete |
| ADR-BDC-1104 | yes / yes / yes | 0.67 | 32 peers; complete |
| ADR-BDC-1105 | yes / yes / yes | 0.68 | 32 peers; complete |
| ADR-BDC-1106 | yes / yes / yes | 1.00 | 32 peers; complete |
| ADR-BDC-1107 | yes / yes / yes | 0.82 | 32 peers; complete |
| NFR-BDC-1101 | yes / yes / yes | 0.89 | 32 peers; complete |
| NFR-BDC-1102 | yes / yes / yes | 0.98 | 32 peers; complete |
| NFR-BDC-1103 | yes / yes / yes | 0.91 | 32 peers; complete |
| REQ-BDC-1101 | yes / yes / yes | 1.00 | 32 peers; complete |
| REQ-BDC-1102 | yes / yes / yes | 0.92 | 32 peers; complete |
| REQ-BDC-1103 | yes / yes / yes | 0.98 | 32 peers; complete |
| REQ-BDC-1104 | yes / yes / yes | 0.96 | 32 peers; complete |
| REQ-BDC-1105 | yes / yes / yes | 0.86 | 32 peers; complete |
| REQ-BDC-1106 | yes / yes / yes | 0.98 | 32 peers; complete |
| REQ-BDC-1107 | yes / yes / yes | 0.98 | 32 peers; complete |
| REQ-BDC-1108 | yes / yes / yes | 0.96 | 32 peers; complete |
| REQ-BDC-1109 | yes / yes / yes | 0.97 | 32 peers; complete |
| REQ-BDC-1110 | yes / yes / yes | 0.96 | 32 peers; complete |
| REQ-BDC-1111 | yes / yes / yes | 0.92 | held D7 |
| REQ-BDC-1112 | yes / yes / yes | 0.88 | 32 peers; complete |
| REQ-BDC-1113 | yes / yes / yes | 0.97 | 32 peers; complete |
| REQ-BDC-1114 | yes / yes / yes | 0.97 | 32 peers; complete |
| REQ-BDC-1115 | yes / yes / yes | 0.98 | 32 peers; complete |
| REQ-BDC-1116 | yes / yes / yes | 1.00 | 32 peers; complete |
| REQ-BDC-1117 | yes / yes / yes | 0.66 | 32 peers; complete |
| REQ-BDC-1118 | yes / yes / yes | 0.98 | 32 peers; complete |
| REQ-BDC-1119 | yes / yes / yes | 0.98 | 32 peers; complete |
| REQ-BDC-1120 | yes / yes / yes | 0.84 | 32 peers; complete |
| REQ-BDC-1121 | yes / yes / yes | 0.97 | 32 peers; complete |
| REQ-BDC-1122 | yes / yes / yes | 0.98 | 32 peers; complete |
| REQ-BDC-1123 | yes / yes / yes | 0.96 | 32 peers; complete |

Cross-record findings and resolutions:

| Kind | Records/concern | Resolution |
| --- | --- | --- |
| Conflict | 1105/1106 rejection boundary versus 1108 writes | Owner-defined admitted writes exclude 400/404/409 requests; fresh 1108 has three separate duties. |
| Conflict | NFR1102 restart delivery versus 1109 terminal entries | State-preserving crash recovery resumes under 1109; refused entries are not blindly resent. |
| Gap | 1108/1109 after-edge creation | Owner added 1121 for same-transaction edges to referenced pending local creates. |
| Conflict | 1109/1112 queue barrier after conflict resolution | Resolved state and 1122 release later writes and define future expected revisions. |
| Definition | Awaiting-only outbox glossary excluded terminal states | Owner-approved definitions cover stored writes and their current delivery/resolution state. |
| Gap | 1123/1109 refused offline claim blocked later writes | Fresh 1123 sets the entry to resolved and replaces the local row with bd's current row immediately. |
| Conflict | 1112/ADR1104 conflict retention versus 1123 claim refusal | Owner defines conflict by failed revision precondition, including already_exists creates. A claim carries no expected revision, so its refusal is not a conflict. |
| Conflict | 1105 project mismatch versus 1123 offline success | 1123 applies only to admitted claims after project and local validation. |
| Definition overlap | ADR1105/ADR1107 monty-invoke bodies | One owner-supplied neutral shared definition from sc-runtime v0.7.0 replaces both contextual bodies. |
| Source alignment | 1103 versus D1/computed ready, ADR1101 versus Q23 | Fresh records omit is_blocked and remove the premature future-size figure. |
| Scope | Health duty outside 1106's named concern | Owner removed the separate health duty; 1104 covers it through the spec. The latest 1106 rewrite adds project.enforce as a capability, not a new route. |
| Gap, held | 1111 positive pull acquisition and local membership | Corrected source exists, but rewrite and acceptance remain held for D7. Unresolved; excluded from acceptance. |

Evidence entry point: [.sc/judge-jev/README.md](https://github.com/randlee/beads-cache/blob/docs/phase-e-records/.sc/judge-jev/README.md). The final quality summary selects actual final-context gates. Canonical 33-record peer reviews and their preserved full/delta proof are under review/owner-design-final. final-freeze.json pins index33v5 and definitions33v6. Definitions v3 corrects provenance, v4 updates the two v0.7.1 template consumers, v5 corrects 1105’s error terms, and v6 updates 1106’s capability names. Their fresh private contexts match, and every other supplied context is unchanged. The exact generation commit will be recorded by E0.1; the stale v0.7.0 hash is absent. accepted.jsonl contains 32 candidates and excludes 1111.

Validation: fresh Raptor import has 33 files/records and zero issues, exactly matching all frozen imported objects; validate and doctor pass with zero errors/warnings; product boundary lint passes after the architect classified docs/plans/** as planning provenance; all 57 boundary tests pass, including rejection under docs/records/** and crates/**. Restored the exact CLI scenario example removed with a legacy record; the unchanged focused harness test passes 1/1. Retired 274 legacy sections across 24 files while preserving architecture context and boundary tables. Rust code and Rust tests are unchanged; boundary lint and its regression tests were updated under the explicit architect ruling. CI is rerunning after this push; no merge is requested.

-- bcs@beads-cache
