import json,hashlib
from pathlib import Path
w=Path('.sc/judge-jev/review/r3/ADR-BDC-1104'); root=Path('.')
freeze=json.load(open('.sc/judge-jev/review/r3/freeze.json'));idxp=Path(freeze['index']);defp=Path(freeze['definitions'])
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
assert sha(idxp)==freeze['index_sha256'];assert sha(defp)==freeze['definitions_sha256']
x=json.load(idxp.open());rs={r['id']:r for r in x['requirements']+x['decisions']};rid='ADR-BDC-1104';ids=sorted(set(rs)-{rid})
live=json.load((w/'crosscheck.json').open());assert live['success'] and live['data']['dry_run'] is False
assert set(e['partner'] for e in live['data']['entries'])==set(ids);assert not live['data']['skipped']
notes={
'NFR-BDC-1101':'Local read/write answers do not wait for bd. Serving ours during an open conflict preserves that availability; conflict handling is later delivery behavior.',
'NFR-BDC-1102':'Crash recovery preserves acknowledged writes and their existing outbox states. Keeping conflict versions does not reset or redeliver preserved conflict entries.',
'NFR-BDC-1103':'Controlled deterministic tests apply to verification. The ADR imposes no sleep, clock, race or load requirement.',
'REQ-BDC-1101':'Framework provenance governs runtime ownership; the ADR chooses a domain conflict representation without replacing framework storage.',
'REQ-BDC-1102':'Pinned schema/wire/fixture provenance does not require a fabricated common base for a local create that bd has never accepted.',
'REQ-BDC-1103':'Matching bd schema names and omitting materialized blocked state do not prohibit additional cache conflict records; no legacy-schema migration is introduced.',
'REQ-BDC-1104':'The bd /v0 wire contract and handshake remain unchanged. Dolt-shaped local conflicts arise from later delivery, rather than altering accepted HTTP operation responses.',
'REQ-BDC-1105':'Database mount separation and project checks identify the database of a stored conflict; the ADR does not combine database identities or relax header checking.',
'REQ-BDC-1106':'Implemented capability advertisement and unsupported-operation errors do not change with the internal conflict representation.',
'REQ-BDC-1107':'Cache conflict administration fits bdc cache; bd verbs still use stock bd. The ADR adds no top-level command or replacement bd verb.',
'REQ-BDC-1108':'Writes commit locally with their outbox entry without contacting bd. Conflicts are recorded later when delivery finds a failed precondition; both versions remain available.',
'REQ-BDC-1109':'A failed-precondition entry is not resent. Keeping its conflict rows until resolution is compatible with the pusher stopping that entry and preserving per-issue/after-edge ordering.',
'REQ-BDC-1110':'A refused already-existing create is a conflict and has no common prior row. The ADR preserves ours/theirs with absent base and does not change an accepted create id.',
'REQ-BDC-1111':'Owner-locked ANC-013v2 retains open conflicts even outside scopes until resolved, matching the ADR preservation interval. Later pruning after resolution is not prohibited by this ADR.',
'REQ-BDC-1112':'The requirement is the explicit operational refinement of this architecture decision: store base/ours/theirs, absent base for a conflicted create, keep both until resolved, choose a resolution. Ownership is clear; compatible restatement is not an unresolved duplicate.',
'REQ-BDC-1113':'The updated hook receives base=null for a conflicted create, matching the ADR absent-base representation. Configured/unconfigured/failing-hook rules do not discard conflict versions.',
'REQ-BDC-1114':'Computed ready/blocked results use stored issues/dependencies and require no materialized blocked state. Additional conflict versions are not a stored ready/blocked answer.',
'REQ-BDC-1115':'The async backend contract and feature-gated sync variant govern access to bd; the ADR neither forks that contract nor adds blocking calls.',
'REQ-BDC-1116':'The CLI backend transports writes to bd and reports failures; the cache owns the resulting conflict records. The ADR does not substitute another transport.',
'REQ-BDC-1117':'Remote-only HTTP and no supervised bd serve remain intact. Conflict handling is transport-independent and starts no process.',
'REQ-BDC-1118':'Python is only the daemon HTTP client; it contains no cache/store/sync implementation. The ADR assigns conflict persistence to the cache, so the model restriction lead compares different component owners.',
'REQ-BDC-1119':'Typed admin operations generate MCP tools, including conflict administration; the ADR specifies no hand-written MCP tool.',
'REQ-BDC-1120':'Per-database files may close after idle and reopen without deleting persisted conflict rows. File lifecycle is separate from version retention.',
'REQ-BDC-1121':'After-edge dependants remain pending while a prerequisite is refused/conflicted. Stored conflict versions are compatible with that blocking state and are not silently delivered or remapped.',
'REQ-BDC-1122':'Resolution sets the old entry resolved and rebases only later guarded entries. The ADR preservation interval ends at resolution; it leaves outbox payload/state and revision chaining to the requirement.',
'REQ-BDC-1123':'Refused unguarded offline claims are explicitly outside the defined conflict category, so replacing their local row is not discarding a version of a stored conflict under this ADR.',
'ADR-BDC-1101':'The clean runtime rewrite preserves only implementation/test references from old crates; this newly authored conflict policy imports no legacy application architecture.',
'ADR-BDC-1102':'One daemon with per-database mounts establishes the hosting boundary, while this ADR chooses the conflict representation within each database.',
'ADR-BDC-1103':'Local writes/outbox may diverge from bd and create conflicts. Preserving those versions for resolution is the intended follow-on behavior, not a rollback to bd.',
'ADR-BDC-1105':'CLI by default and HTTP for configured remotes both feed the same conflict policy; no bd serve supervision or Monty bd transport is added.',
'ADR-BDC-1106':'Shared backend crates and async feature choices do not transfer cache conflict-store ownership into the backend crates or require consumers to duplicate storage.',
'ADR-BDC-1107':'The consumer-neutral configured hook can notify a resolver, as this ADR says. The ADR does not require a shipped notification script or product consumer name; no hook is invented for unconfigured deployments.'}
assert set(notes)==set(ids)
def clause(r):
 if 'requirement_statement' in r:return [s['text'] for s in r['requirement_statement']['statements']]
 return [r['decision']['text']]
readings=[{'candidate':rid,'peer':p,'finding':'none','governing_imported_clauses':clause(rs[p]),'assessment':notes[p]} for p in ids]
coverage=[
 {'source':'ADR-BDC-1104 brief at 3f773b1; ANC-014; ruling 01MAG42MA06K1A0EGD1PQA394R','clause':'Dolt-shaped base/ours/theirs; keep both until resolved; no fabricated base for a conflicted create','covered_by':'Decision first and second sentences; REQ-BDC-1112.s1-s3; REQ-BDC-1113.s1 base=null'},
 {'source':'ADR-BDC-1104 brief at 3f773b1','clause':'bd is backed by Dolt; two-sided edits rare; no version discarded','covered_by':'Context and positive consequences'},
 {'source':'ADR-BDC-1104 brief at 3f773b1','clause':'Reject last-writer-wins (data loss) and refuse-on-conflict (blocks offline work)','covered_by':'Alternatives 1 and 2 each name reason'},
 {'source':'ADR-BDC-1104 brief at 3f773b1','clause':'Familiar Dolt shape and hook notification; accumulation, local divergence and extra conflict storage costs','covered_by':'Positive and negative consequences; tripled rows explicitly conditioned on an existing base'}]
leads=[]
for e in live['data']['entries']:
 r=e['relation'];restrict=sum(r.get(k,0) for k in ['A restricts B','B restricts A','both'])
 if restrict>=.4 or e['overlap_p']>=.7:
  leads.append({'entry':e,'restriction_sum':restrict,'resolution':notes[e['partner']],'finding':'none'})
result={'record_id':rid,'complete':True,'outcome':'pass','compared_records':ids,'index':str(idxp),'index_sha256':sha(idxp),'definitions':str(defp),'definitions_sha256':sha(defp),'candidate_sha256':sha('docs/records/ADR-BDC-1104.md'),'whole_imported_records_read':sorted(rs),'attached_definitions_reviewed':True,'crosscheck':str(w/'crosscheck.json'),'dry_run':str(w/'dry-run.json'),'pairs':live['data']['pairs'],'requests':live['data']['requests'],'skipped':live['data']['skipped'],'findings':[],'source_coverage':coverage,'pair_readings':readings,'model_leads':leads,'quality_rerun':False,'record_or_definition_edits':False,'acceptance':'Review complete; parent packages final acceptance'}
(w/'cross-record-review.json').write_text(json.dumps(result,indent=2)+'\n'); print('Complete:',len(ids),'peers,',live['data']['pairs'],'pairs; no findings; hashes verified.')
