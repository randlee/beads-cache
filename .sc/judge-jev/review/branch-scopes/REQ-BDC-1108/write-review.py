import hashlib,json
from pathlib import Path
b=Path('.sc/judge-jev/review/branch-scopes'); out=b/'REQ-BDC-1108'; a=Path('.sc/judge-jev/author/REQ-BDC-1108/rewrite-branch-scopes')
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
freeze=json.loads((b/'freeze.json').read_text()); index=json.loads((b/'index.json').read_text()); quality=json.loads((a/'index.json').read_text()); actual=json.loads((out/'crosscheck.json').read_text())
assert sha(b/'index.json')==freeze['index_sha256']; assert sha(b/'definitions.ttl')==freeze['definitions_sha256']
records=index['requirements']+index['decisions']; peers=sorted(r['id'] for r in records if r['id']!='REQ-BDC-1108')
assert len(records)==37 and len(peers)==36
assert next(r for r in records if r['id']=='REQ-BDC-1108')==next(r for r in quality['requirements'] if r['id']=='REQ-BDC-1108')
assert actual['success'] and not actual['data']['dry_run'] and not actual['data']['skipped']
assert set(peers)=={e['partner'] for e in actual['data']['entries']}
notes={
'NFR-BDC-1101':'Cached write local answers and no waiting on bd support 1108.s2. NFR covers availability/latency for reads and writes; 1108 specifies commit and atomic enqueue.',
'NFR-BDC-1102':'Preservation after restart strengthens durability of acknowledged cached writes; its admitted cached write definition matches 1108. Forwarded writes are expressly outside this scope.',
'NFR-BDC-1103':'Deterministic verification requirements impose no different write/acknowledgement behavior.',
'REQ-BDC-1101':'Sc-runtime scaffold and runtime ownership coexist with local write transaction behavior.',
'REQ-BDC-1102':'Pinned schema, wire and conformance inputs do not require contacting bd during a cached write.',
'REQ-BDC-1103':'Schema naming and absence of materialized is_blocked impose no contradictory write or outbox behavior.',
'REQ-BDC-1104':'Protocol compatibility does not require direct bd execution of cached operations; admission excludes project/validation/guard refusals.',
'REQ-BDC-1105':'Mount confinement and project check precede admission. A project refusal is outside admitted cached writes and changes nothing.',
'REQ-BDC-1106':'Attached cached write operation set is exactly the advertised cached operation set. Online additional bd capabilities do not make forwarded writes cached.',
'REQ-BDC-1107':'CLI/admin exposure and stock bd client compatibility are client surfaces; the daemon can satisfy their cached writes locally.',
'REQ-BDC-1109':'Pusher delivery and retry/refusal ordering govern the outbox after the atomic local commit, not initial admission or answering.',
'REQ-BDC-1110':'Local ID minting accompanies local create; later upstream collision is a delivery conflict, distinct from a locally refused request.',
'REQ-BDC-1111':'Pull retention and pending/conflict protection complement local commit and outbox persistence; deletion after upstream reporting has distinct conditions.',
'REQ-BDC-1112':'Stored conflict versions and resolution choices concern later sync conflicts, not initial cached write admission.',
'REQ-BDC-1113':'Conflict hook execution occurs when a conflict is recorded; it does not require bd contact before an admitted cached write is answered.',
'REQ-BDC-1114':'Read-time ready/blocked calculations and absence of materialized state permit atomic cached writes.',
'REQ-BDC-1115':'Backend interface and async/sync packaging concern transport abstraction, not mandatory request-time bd contact.',
'REQ-BDC-1116':'CLI transport is used when contacting bd is needed; it does not require a bd call on every cached write.',
'REQ-BDC-1117':'HTTP transport selection likewise does not mandate using it during admitted cached write handling.',
'REQ-BDC-1118':'Python package is only a daemon HTTP client; daemon-side cache/store/outbox behavior in 1108 is not Python-package logic.',
'REQ-BDC-1119':'Generating MCP tools from administrative operations imposes no alternate cached write transaction contract.',
'REQ-BDC-1120':'A cached write can reopen its database file and commit/answer locally. Separate 1120/1126 collateral wording issue escalated; this is not a 1108 pair conflict.',
'REQ-BDC-1121':'Canonical /v0 write now means admitted cached operations and excludes forwarded writes. Same-transaction after-edges refine the outbox insertion transaction without extra bd contact.',
'REQ-BDC-1122':'Resolution-state changes and later guarded-entry rebasing concern delivery after local write acceptance; they preserve unguarded behavior.',
'REQ-BDC-1123':'Admitted offline claims are cached writes: local success and an outbox entry agree with 1108. Later bd refusal resolves the entry and refreshes the row; it is not a local 400/404/409 refusal.',
'REQ-BDC-1124':'Scope registration/removal and retention protect pending writes; they impose no alternate transaction or acknowledgement rule.',
'REQ-BDC-1125':'bdc sends protocol messages to the configured daemon URL; daemon receipt of cached writes need not contact upstream bd.',
'REQ-BDC-1126':'Offered uncached operations are disjoint from admitted cached operations. Online forwarding/offline 503/undefined-operation 404 do not acquire a local write or outbox entry under 1108.',
'REQ-BDC-1127':'Forwarded writes explicitly exclude cached writes. Their no-local-commit/no-outbox duties are disjoint from 1108, with effects arriving through ordinary pull.',
'ADR-BDC-1101':'Fresh runtime scaffold decision does not change admitted cached write semantics.',
'ADR-BDC-1102':'One daemon and database mount approach permits branch-local cached transactions; refined branch mounts do not conflict with local acceptance.',
'ADR-BDC-1103':'Decision is expressly cached-scoped: local authority and atomic durable outbox match 1108; forwarded writes execute upstream under 1126/1127.',
'ADR-BDC-1104':'Conflict versions and later resolution support local service while conflicted; admission refusals and later delivery conflicts remain distinct.',
'ADR-BDC-1105':'Default CLI/optional remote HTTP transport decision lets the pusher bear bd latency; it requires no request-time upstream call for cached writes.',
'ADR-BDC-1106':'Shared backend/library publication is independent of local write acknowledgement semantics.',
'ADR-BDC-1107':'Generic conflict job consumer ownership does not alter cached write commit/answer/outbox duties.'
}
assert set(notes)==set(peers)
entries=actual['data']['entries']
findings=[
{'kind':'overlap','pair':['REQ-BDC-1108','NFR-BDC-1101'],'source':'Actual crosscheck NFR-BDC-1101.s2 overlap_p=0.90; manual whole records and attached cached-operation/local-store definitions.','status':'resolved-compatible','resolution':notes['NFR-BDC-1101'],'scores':{'overlap_p':.9,'restriction_sum':.05}},
{'kind':'restriction','pair':['REQ-BDC-1108','REQ-BDC-1118'],'source':'Actual crosscheck REQ-BDC-1118.s2 restriction probability sum=0.92; manual complete Python client requirement and daemon/Python-package definitions.','status':'resolved-false-positive','resolution':notes['REQ-BDC-1118'],'scores':{'overlap_p':0,'restriction_sum':.92}}
]
review={
'record_id':'REQ-BDC-1108','complete':True,'compared_records':36,'index':str(b/'index.json'),'index_sha256':sha(b/'index.json'),'definitions':str(b/'definitions.ttl'),'definitions_sha256':sha(b/'definitions.ttl'),
'freeze':str(b/'freeze.json'),'source_commit':freeze['source_commit'],'definition_ruling':freeze['definition_ruling'],'accepted':False,'own_record_quality_object_unchanged':True,
'manual_reading':{'all_37_imported_objects_read':True,'all_attached_definitions_read':True,'unique_definition_nodes_read':150,'definition_bodies':str(out/'reviewed-definition-bodies.json'),'method':'Full imported objects and all attached definition bodies; no record Markdown used as review input.'},
'crosscheck':{'dry_run':str(out/'dry-run.json'),'actual':str(out/'crosscheck.json'),'against_all':True,'split':True,'project':'beads-cache','definitions_argument_used':False,'success':True,'pairs':actual['data']['pairs'],'requests':actual['data']['requests'],'skipped':[],'model':actual['data']['model'],'unique_partners':36},
'source_coverage':{'source_input':str(a/'input.json'),'concern':'When a /v0 write is acknowledged','statement_limit':3,'covered':[{'source':'Admitted cached write commits locally','record':'REQ-BDC-1108.s1'},{'source':'Answer without contacting bd','record':'REQ-BDC-1108.s2'},{'source':'Outbox entry inserted in same transaction','record':'REQ-BDC-1108.s3'},{'source':'400/404/409 refusals are not admitted and change nothing','record':'Attached definition of admitted cached /v0 write; membership boundary, not an extra independent requirement'},{'source':'Forwarded writes excluded','record':'Cached operation membership; forwarding owned by REQ-BDC-1126/1127'}],'missing':[],'unsupported_obligations':[]},
'findings':findings,'unresolved_findings':[],
'pair_reading':[{'pair':['REQ-BDC-1108',p],'whole_objects_read':True,'attached_definitions_read':True,'status':'compatible-or-disjoint','resolution':notes[p],'actual_split_entries':sum(e['partner']==p for e in entries)} for p in peers],
'collateral_observations':[{'kind':'scope-conflict','pair':['REQ-BDC-1120.s4','REQ-BDC-1126.s1/s2'],'source':'Imported REQ-BDC-1120.s4 requires a request after SQLite closure to be answered from that file; imported REQ-BDC-1126 requires offered uncached requests to receive upstream response or offline 503. Attached 1120 definitions contain no cached-request qualifier.','status':'escalated-to-parent','resolution':'Parent must triage lifecycle-versus-forwarding wording; no frozen record edited and no unsupported cached qualifier assumed. This is outside the 1108 pair set.'}],
'phase_acceptance':'Parent coordinates the complete changed-record review and resolves collateral corpus issues.'}
(out/'cross-record-review.json').write_text(json.dumps(review,indent=2)+'\n')
print(json.dumps({'manifest':str(out/'cross-record-review.json'),'manifest_sha256':sha(out/'cross-record-review.json'),'index_sha256':review['index_sha256'],'definitions_sha256':review['definitions_sha256'],'compared_records':36,'own_unresolved':0,'collateral_escalated':1},indent=2))
