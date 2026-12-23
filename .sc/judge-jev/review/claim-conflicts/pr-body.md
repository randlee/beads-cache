A queued offline claim refused by bd while its issue still exists now remains a full conflict. The cache keeps the local claimed row, stores base/ours/theirs, runs the configured conflict hook and retains the outbox entry in conflict until explicit resolution. A deletion-related 404 resolves its entry before guarded local-row removal.

Fresh req-author/sc-compose rewrites of REQ-BDC-1112 and REQ-BDC-1123 plus new REQ-BDC-1128 apply the owner’s 2026-12-23 ruling. No-resend stays with REQ-BDC-1109 and resolution with REQ-BDC-1122. The hook retains its existing configured/no-hook behavior and consumer neutrality.

Validation: all three candidates passed three actual identical-input quality runs (lowest gating medians 0.94, 0.97 and 0.96). Nine unchanged consumers of the owner-approved shared conflict definition passed fresh three-run context checks; no borderline gating answers. All 12 affected records have full review against 37 peers, with zero unresolved findings. The other 26 object/context pairs retain frozen quality evidence.

Raptor imports 38 records with zero issues; final definition doctor has zero errors/warnings; SQLite round-trip preserves all 38 objects; product boundary lint passes. Targeted plan-record existence checks resolve REQ-BDC-1128 in E2.2/E2.3/E2.4. No Rust implementation changes or phase acceptance are claimed.

| Compared records | Shared behavior | Finding | Source and resolution |
| --- | --- | --- | --- |
| REQ-1123 / REQ-1128 / REQ-1112 | Refused existing-issue claim | No unresolved conflict | Full conflict replaces silent resolution; local claim retained, configured hook runs; owner4934353d and shared-term ruling01MAH1V235WCZV9F51J16GJG9E |
| REQ-1123 / REQ-1111 | Deleted-issue 404 and pending-work pin | Source ambiguity resolved | Separate resolved-entry duty precedes guarded row deletion; ab305fba/e13a341d, limit4 metadata36cdf946 |
| REQ-1112 / REQ-1109 | Retention of conflicted outbox entry | Gap resolved | Owner confirmed missing duty and added fourth statement at b226a919; fresh candidate and full final review |
| REQ-1128 / REQ-1113 / ADR-1107 | Configured conflict hook | Compatible refinement | Reuses existing hook configuration, no-hook and failure-isolation rules; no built-in notification promise |
| REQ-1128 / REQ-1109 / REQ-1122 | Conflict entry and later resolution | Compatible refinement | Entry stays conflict until resolution; original refused write is never resent; resolution releases later pending entries |
| Three fresh records plus nine definition consumers / all 37 peers each | Whole-corpus terms and duties | No unresolved findings | Whole imported objects and attached definitions read; original full comparisons plus final live peer deltas and exact unchanged-pair proofs retained |

Short IDs in the table use the BDC namespace. `.sc/judge-jev/README.md` links exact author inputs, raw judgments, definition snapshots, owner rulings and per-record review manifests. The first REQ-1112 candidate passed quality but was blocked by the retention source gap; its evidence remains preserved and excluded from selection. The corrected source received a fresh candidate. No confidence tuning or gate changes.

Draft PR into `plan/phase-e`; merge remains with the phase lead after review and CI.

-- bcs@beads-cache
