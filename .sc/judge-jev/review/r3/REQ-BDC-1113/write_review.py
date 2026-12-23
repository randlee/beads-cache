import json,hashlib
from pathlib import Path
W=Path('.sc/judge-jev/review/r3/REQ-BDC-1113');P=Path('.sc/judge-jev/review/r3');rid='REQ-BDC-1113'
x=json.load(open(P/'index-v2.json'));freeze=json.load(open(P/'freeze.json'));raw=json.load(open(W/'crosscheck.json'));dry=json.load(open(W/'dry-run.json'))
assert raw['success'] and raw['data']['dry_run'] is False and dry['success']
records={r['id']:r for r in x['requirements']+x['decisions']};peers=sorted(set(records)-{rid});assert len(peers)==32
assert {e['partner'] for e in raw['data']['entries']}==set(peers) and not raw['data']['skipped']
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
assert sha(P/'index-v2.json')==freeze['index_sha256'];assert sha(P/'definitions-v2.ttl')==freeze['definitions_sha256']
reasons={
'NFR-BDC-1101':'Local request answers do not wait on bd; this record governs jobs upon recorded conflicts, not waiting on bd for those answers. Hook failure isolation imposes no bd request wait.',
'NFR-BDC-1102':'Crash recovery preserves writes and delivery states; this record governs configured job invocation. No state-reset or redelivery exception is imposed by the hook.',
'NFR-BDC-1103':'Controlled hook inputs and controlled failure/timeout outcomes in the acceptance criteria are compatible with deterministic tests; no timing or sleep test requirement is added.',
'REQ-BDC-1101':'The runtime supplies the app platform, while the hook invokes a configured sc-runtime job. No replacement daemon/config/transport/storage implementation is required.',
'REQ-BDC-1102':'Pinned bd schema/wire/fixture provenance does not conflict with hook invocation on recorded local conflicts.',
'REQ-BDC-1103':'The schema-name and no-materialized-blocking rules concern persistence layout; hook input and failure isolation add no forbidden schema column or legacy migration.',
'REQ-BDC-1104':'The bd /v0 protocol is the public request contract; the consumer hook is a separate internal configured job input, not an extra public protocol route.',
'REQ-BDC-1105':'Per-database mounts and one shared daemon identify the database passed to the hook. Hook invocation does not add a server/process or alter header checks.',
'REQ-BDC-1106':'The exact /v0 capability list is unchanged. A conflict hook job is not another /v0 operation or advertised capability.',
'REQ-BDC-1107':'Stock bd owns bd verbs and bdc owns cache/daemon groups; job invocation does not create an additional bdc command group.',
'REQ-BDC-1108':'Local writes commit and enqueue without contacting bd; this record triggers on recording a collision, not on local acknowledgement, and does not require waiting on bd.',
'REQ-BDC-1109':'The pusher order/retry/refusal policy stays in force. A failing or timed-out hook cannot stop delivery but does not make an ineligible entry eligible or retry a refused entry.',
'REQ-BDC-1110':'An already-held create id produces a recorded conflict; that is the conflicted-create case for which this hook receives base=null. Accepted IDs remain fixed.',
'REQ-BDC-1111':'The scope/offline-closure and pending-work retention rules govern stored beads. Hook invocation does not prune a conflict or expand cache membership.',
'REQ-BDC-1112':'Conflict storage explicitly keeps ours and theirs with absent base for a conflicted create. This record passes the same versions to the hook with null for absent base; storage retention and hook delivery have distinct ownership.',
'REQ-BDC-1114':'Ready/blocked computation is independent of conflict job execution; no materialized answer state is introduced.',
'REQ-BDC-1115':'The shared backend trait methods and feature gates concern bd access, whereas the conflict hook is an sc-invoke job. No trait method or sync default is added.',
'REQ-BDC-1116':'CLI transport selection does not define consumer hook invocation. The hook does not replace the required bd --json transport.',
'REQ-BDC-1117':'HTTP remote transport and prohibition on managing bd serve remain unchanged; a configured conflict job does not require a bd serve child.',
'REQ-BDC-1118':'The Python package is only an HTTP client, while hooks run in the daemon through sc-invoke. This record requires no Python-package cache/store/sync implementation.',
'REQ-BDC-1119':'MCP tools derive from typed admin operations. The configured job is not a new hand-written MCP tool.',
'REQ-BDC-1120':'Per-database SQLite lifecycle is independent of hook invocation; the job input database identifies the conflict without changing file ownership or idle-close rules.',
'REQ-BDC-1121':'Outbox after-edges and refusal/conflict dependencies remain pending as required. Hook failure isolation does not clear an after-edge or change entry states.',
'REQ-BDC-1122':'Resolving a conflict sets resolved state and rebases later guarded entries. Running the hook upon recording does not resolve that conflict or alter the guarded revision chain.',
'REQ-BDC-1123':'A refused unguarded offline claim is not a conflict under the shared conflict definition, so it does not trigger this hook. Its resolved state and bd-row replacement are separate duties.',
'ADR-BDC-1101':'The fresh runtime scaffold and reference-only legacy code policy are preserved; hook jobs use the runtime job model rather than carrying old architecture into the product.',
'ADR-BDC-1102':'Per-database /v0 mounts and one daemon are unaffected by the consumer hook input and execution rules.',
'ADR-BDC-1103':'Local source-of-truth and transactional outbox establish the writes that may later collide. Hook execution is downstream of conflict recording and does not change write atomicity.',
'ADR-BDC-1104':'The rewritten ADR explicitly stores absent base for a conflicted create, never a fabricated row. Hook base=null is the matching job-input representation. Its positive hook consequence is design context, not a competing invocation rule.',
'ADR-BDC-1105':'CLI-first and remote-only HTTP remain the bd transport policy. Monty is reserved for hooks/jobs, consistent with the configured job here.',
'ADR-BDC-1106':'Three shared backend crates and async/sync feature policy concern bd access. No extra backend crate or consumer-specific backend behavior is added by hook invocation.',
'ADR-BDC-1107':'The ADR owns the configured sc-invoke job, generic Monty run host, consumer neutrality, and no shipped script. This record owns when to invoke it, input values, and failure isolation; no product notification implementation is mandated.'
}
assert set(reasons)==set(peers)
readings=[]
for peer in peers:
 r=records[peer]
 evidence=[s['text'] for s in r.get('requirement_statement',{}).get('statements',[])] if 'requirement_statement' in r else [r['decision']['text']]
 readings.append({'record_id':peer,'finding':'none','evidence':evidence,'analysis':reasons[peer],'whole_imported_record_and_attached_definitions_read':True})
review={'record_id':rid,'complete':True,'result':'no unresolved conflict, overlap or gap findings','compared_records':peers,'index':str(P/'index-v2.json'),'index_sha256':freeze['index_sha256'],'definitions':str(P/'definitions-v2.ttl'),'definitions_sha256':freeze['definitions_sha256'],'candidate_sha256':sha('docs/records/REQ-BDC-1113.md'),'dry_run':str(W/'dry-run.json'),'live_crosscheck':str(W/'crosscheck.json'),'actual_live':True,'split_pairs':raw['data']['pairs'],'requests':raw['data']['requests'],'skipped':raw['data']['skipped'],'findings':[],
'pair_readings':readings,'source_coverage':[
{'clause':'Configured conflict hook runs once with database, issue id, base, ours, theirs; base absent for conflicted create.','record_statement':1,'covered':True,'evidence':'Current record brief at source commit3f773b1; explicit arch ruling01MAG42MA06K1A0EGD1PQA394R states hook base=null, never fabricated.'},
{'clause':'No configured conflict hook runs nothing.','record_statement':2,'covered':True,'evidence':'Current record brief clause2; configured job semantics owned by ADR-BDC-1107.'},
{'clause':'A failing or timed-out conflict hook does not stop outbox delivery.','record_statement':3,'covered':True,'evidence':'Current record brief clause3; REQ-BDC-1109 continues to own entry eligibility/order/retry.'}],
'resolved_source_provenance':[{'pair':['REQ-BDC-1113','ADR-BDC-1104'],'shared_concern':'Base absence for a conflicted create','prior_issue':'Earlier generic rows wording could imply a fabricated base.','resolution':'Arch ruling01MAG42MA06K1A0EGD1PQA394R authorized both rewrites; final ADR explicitly stores absent base and this final REQ passes base=null.','status':'resolved'}],
'probability_review':'All 70 comparisons read; probabilities are leads only. No restriction sum>=0.4 or overlap>=0.7. ADR1104 overlap0.69 was examined explicitly as compatible design context versus operational hook duty, not duplicate ownership.',
'quality_rerun':False,'record_or_definition_edits':False}
(W/'cross-record-review.json').write_text(json.dumps(review,indent=2)+'\n')
print('Complete:',len(peers),'peers;',raw['data']['pairs'],'split pairs;',raw['data']['requests'],'requests; no unresolved findings.')
