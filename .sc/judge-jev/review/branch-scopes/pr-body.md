Align the Phase E record contracts with database-and-branch mounts, registered-scope retention, the bd-compatible client, and the separation between cached operations and HTTP forwarding. Cached writes retain local commit/outbox guarantees; CLI-only mounts refuse offered uncached operations, while reachable HTTP mounts forward them after validation.

This batch contains 11 from-scratch rewrites and four new records (REQ-BDC-1124–1127). REQ-BDC-1123 remains the offline-claim record. All writing went through sc-compose and req-author using architect-approved briefs. The owner also authorized the shared cached-write definition and canonical Dolt branch definition.

Validation: 37 Raptor records, zero import issues; selected quality evidence is three actual identical-input runs per fresh candidate or changed context, with no borderline gating medians. All 15 candidates plus the unchanged REQ-1121 definition consumer have complete review against 36 peers. Unchanged pairs retain evidence only after exact imported-object and attached-term/text comparisons. Definition doctor reports zero errors/warnings; SQLite round-trip preserves all 37 objects; product boundary lint passes. No Rust implementation changes are included.

| Compared records | Shared behavior | Finding | Evidence and resolution |
| --- | --- | --- | --- |
| REQ-1105 / REQ-1126 | Validation versus offline/undefined responses | Conflict resolved | Validation precedes forwarding/503/404; source cfdad44, final REQ-1126 v4 |
| REQ-1120 / REQ-1126 | SQLite lifecycle versus forwarding | Conflict resolved | Cached requests alone drive files; answer-from-store is NFR-1101 rationale; cfdad44/fb25b75 |
| REQ-1111 / REQ-1123 | Refused claim after bd deletion | Conflict resolved | Existing-row replacement and guarded404 deletion are separate duties; c261a8a/fb25b75 |
| ADR-1103 / ADR-1105 | Which callers wait on bd | Context gap resolved | Fresh ADR-1105 separates cached and forwarded callers; ac1d460 |
| ADR-1105 / REQ-1126 | CLI transport cannot forward | Conflict resolved | HTTP+reachable forwards, CLI/unreachable returns503; a642561 |
| REQ-1106 / REQ-1125 | Client capability preflight | Gap resolved | Pinned bd trace requires search/update-claim/list-filter behavior tokens; supported cached tokens advertised, unsupported ones excluded; 45474ae/0966c95/3ee2a69 |
| REQ-1106 / REQ-1125 | Online upstream capability union | Conflict resolved | Upstream tokens added only for forwarded operations; unsupported cached behaviors never enabled; 0966c95 |
| REQ-1125 / REQ-1106 | Context discovery before refusal | Gap resolved | Discovery allowed; unsupported operation request forbidden; 454b920 |
| REQ-1105 / REQ-1111 / REQ-1124 | Shared branch/scope definitions | Definition overlap resolved | Owner selected existing canonical branch body and unified identical scope providers; fresh REQ-1105/1111 context gates |
| All 15 candidates + REQ-1121 / every peer | Whole-corpus obligations and source coverage | No unresolved findings | Final per-record manifests cover all 36 peers; original full comparisons plus actual changed-peer deltas retained |

Record IDs in the table use the BDC namespace. Pinned bd 1.4.2 command tracing verified 48 exact snippets across 18 files against commit ce62805ad0bad50d7dd811df43b2e604117c28d7, including file SHA256s and Git blob IDs. CLI command names were not assumed to be HTTP operation names.

Current selection, raw runs, source rulings and full review evidence are linked from `.sc/judge-jev/README.md`. Failed candidates, diagnostics and source intake blockers remain historical evidence. The initial REQ-1107 joined-list failure and the later REQ-1106 positive/negative-list failure were replaced only after explicit source division; passed superseded forwarding candidates remain excluded. No thresholds, questions or verdict rules changed.

Candidate acceptance does not claim phase acceptance or implementation compliance. This is a draft PR into `plan/phase-e`; merge remains with the phase lead.

-- bcs@beads-cache
