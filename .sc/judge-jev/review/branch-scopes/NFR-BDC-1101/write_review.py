# /// script
# dependencies = ["rdflib"]
# ///
import hashlib,json
from pathlib import Path
from rdflib import Graph,Namespace
W=Path('.sc/judge-jev/review/branch-scopes/NFR-BDC-1101');rid='NFR-BDC-1101'
root=Path('.sc/judge-jev/review/branch-scopes');freeze=json.loads((root/'freeze.json').read_text())
index_path=Path(freeze['index']);defs_path=Path(freeze['definitions'])
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
assert sha(index_path)==freeze['index_sha256'];assert sha(defs_path)==freeze['definitions_sha256']
x=json.loads(index_path.read_text());records={r['id']:r for r in x['requirements']+x['decisions']};assert len(records)==37
raw=json.loads((W/'crosscheck.json').read_text());dry=json.loads((W/'dry-run.json').read_text());assert raw['success'] and dry['success'];assert raw['data']['skipped']==[]
peers=sorted(set(records)-{rid});assert {e['partner'] for e in raw['data']['entries']}==set(peers)
JJ=Namespace('urn:judge-jev:ontology#');REPO=Namespace('urn:raptor:repo:beads-cache#');g=Graph().parse(defs_path)
contexts={}
for record_id in records:
 nodes=set()
 for a in g.subjects(JJ.record,REPO[record_id]):nodes.update(g.objects(a,JJ.definition));nodes.update(g.subjects(JJ.attachedTo,a))
 contexts[record_id]=sorted([{'term':str(g.value(d,JJ['term'])),'text':str(g.value(d,JJ.text)),'source':str(g.value(d,JJ.source))} for d in nodes],key=lambda r:(r['term'],r['text'],r['source']))
reasons={
'NFR-BDC-1102':('compatible','Crash durability preserves acknowledged cached work; NFR1101 governs responding without upstream wait. Durability and responsiveness can both hold.'),
'NFR-BDC-1103':('compatible','Controlled adapter responses and an explicitly unreachable upstream can test NFR1101 without sleeps or real-time deadlines. No numeric responsiveness bound is invented.'),
'REQ-BDC-1101':('unrelated','Framework/workspace provenance does not prescribe when cached operations await bd.'),
'REQ-BDC-1102':('compatible','Pinned schemas and wire fixtures constrain representations; local nonwaiting responses remain possible with those representations.'),
'REQ-BDC-1103':('compatible','bd-compatible local storage layout supplies the data source without requiring a bd call on a request path.'),
'REQ-BDC-1104':('compatible','Serving the pinned v0 protocol and stock-client handshake does not require contacting upstream for cached operations.'),
'REQ-BDC-1105':('compatible','Branch/project validation and one-daemon mounting constrain request destination and validation, not upstream waiting. Validation can use local mount/project information.'),
'REQ-BDC-1106':('compatible','Cached capability advertisement and online union of tokens reported by bd do not explicitly require a synchronous upstream fetch on each context request. Already reported tokens can supply a local context response; no freshness interval or fetch algorithm is added.'),
'REQ-BDC-1107':('compatible','Client command availability and stock-bd interoperability are compatible with the daemon answering cached requests locally.'),
'REQ-BDC-1108':('compatible_refinement','Cached-write acknowledgement without any bd contact is a stronger execution constraint than NFR1101 no upstream wait. NFR1101 also covers cached reads; persistence/outbox admission duties remain owned by1108, so ownership is clear.'),
'REQ-BDC-1109':('compatible','Outbox delivery/retry occurs after local acknowledgement and does not require waiting for bd before an answer.'),
'REQ-BDC-1110':('compatible','Local ID generation and later collision classification support offline cached creation; collision delivery does not block acknowledgement.'),
'REQ-BDC-1111':('compatible','Pull and registered-row retention supply local data for later cached reads. NFR1101 does not require pull itself to succeed without bd.'),
'REQ-BDC-1112':('compatible','Conflict preservation/resolution affects stored versions and later delivery, not waiting for upstream during a cached answer.'),
'REQ-BDC-1113':('compatible','Configured conflict notification is separate from cached request responsiveness; hook failure may not stop delivery and does not impose a synchronous wait on acknowledgement.'),
'REQ-BDC-1114':('compatible','Ready/blocked computation at read time uses held issues and dependencies locally; local computation does not require materialized state or upstream bd.'),
'REQ-BDC-1115':('compatible','Async and feature-gated blocking transport interfaces do not force the daemon to use an upstream transport while answering a cached operation.'),
'REQ-BDC-1116':('compatible','The default CLI transport is used for upstream work such as pulling and pushing; existence/selection does not force request-time calls for cached operations.'),
'REQ-BDC-1117':('compatible','A configured remote HTTP transport may support pull/push and forwarding while cached responses remain local. No bd serve process is required.'),
'REQ-BDC-1118':('compatible_component_separation','The Python package issues HTTP requests and owns no cache/store/sync logic. NFR1101 constrains the daemon response path, so server-side local answers do not place forbidden logic in Python.'),
'REQ-BDC-1119':('unrelated','MCP tool generation is independent of whether cached v0 responses wait on upstream bd.'),
'REQ-BDC-1120':('compatible_pending_delta','On-demand SQLite opening/reopening can supply cached responses locally. The known forwarded-request lifecycle overreach is being corrected by the owner; NFR1101 imposes no requirement that forwarded requests read SQLite.'),
'REQ-BDC-1121':('compatible','The attached /v0-write definition excludes forwarded writes. Atomic after-edges for admitted cached writes do not require bd while acknowledging them.'),
'REQ-BDC-1122':('compatible','Conflict resolution/revision chaining governs later outbox delivery. It does not block local acknowledgement pending bd confirmation.'),
'REQ-BDC-1123':('compatible_pending_delta','Immediate success for an admitted offline claim refines the cached-write responsiveness rule. Subsequent refusal/resolution happens after the local answer; absent-current-row handling awaits the owner-authorized peer rewrite.'),
'REQ-BDC-1124':('compatible','Scope registration/removal controls holdings and pending-work retention; it does not force a bd dependency into cached request answers.'),
'REQ-BDC-1125':('compatible_component_separation','The bdc client sends protocol messages to a configured daemon or bd host. Client-to-server HTTP communication is not the daemon waiting for its own upstream while answering a cached operation. Direct bd-host requests bypass the cache daemon and its local-store guarantee.'),
'REQ-BDC-1126':('compatible_pending_delta','Forwarding and online/offline answers apply only to offered uncached operations, a disjoint set from the cached read/write terms attached to NFR1101. Validation precedence is a known pending peer update, not an expansion of NFR1101.'),
'REQ-BDC-1127':('compatible','Forwarded writes are excluded from cached operations. Their no-local-commit/no-outbox duties do not prohibit the local answers required for cached requests.'),
'ADR-BDC-1101':('compatible','Regeneration/platform ownership sets the runtime basis and introduces no bd wait on cached operations.'),
'ADR-BDC-1102':('compatible','Shared v0 mounts and stock-client compatibility coexist with local cached answers; route layout does not dictate upstream waits.'),
'ADR-BDC-1103':('compatible_refinement','The architecture explicitly scopes local source-of-truth/no-wait behavior to cached operations and separates forwarded writes. NFR1101 states the responsiveness property; ADR supplies the architecture.'),
'ADR-BDC-1104':('compatible','Conflict storage retains local and upstream versions for later resolution without requiring bd before a local cached answer.'),
'ADR-BDC-1105':('compatible','Default CLI/remote-only HTTP selection governs upstream transport, not the cached answer path. Its stated cost is hidden from callers by the cache, consistent with NFR1101.'),
'ADR-BDC-1106':('unrelated','Shared crate publication and API agreement do not prescribe synchronous upstream calls on cached requests.'),
'ADR-BDC-1107':('unrelated','Consumer-neutral hook configuration and messaging ownership do not constrain cached response waiting.'),
}
assert set(reasons)==set(peers)
pair_readings=[]
for peer in peers:
 r=records[peer];assessment,reason=reasons[peer]
 clauses=[s['text'] for s in r.get('requirement_statement',{}).get('statements',[])] if 'requirement_statement' in r else [r['decision']['text']]
 entries=[e for e in raw['data']['entries'] if e['partner']==peer]
 pair_readings.append({'record':peer,'finding':'none','assessment':assessment,'reason':reason,'peer_clauses':clauses,'all_sections_read':list(r),'whole_record_sha256':hashlib.sha256(json.dumps(r,sort_keys=True,separators=(',',':')).encode()).hexdigest(),'attached_definitions_read':contexts[peer],'compared_split_pairs':len(entries)})
leads=[]
for e in raw['data']['entries']:
 restriction=sum(e['relation'].get(k,0) for k in ['A restricts B','B restricts A','both'])
 if e['overlap_p']>=.7 or restriction>=.4:
  leads.append({**e,'restriction_sum':round(restriction,3),'classification':'lead only; no finding','disposition':reasons[e['partner']][1]})
result={'record_id':rid,'complete':True,'snapshot_review_complete':True,'final_corpus_review_complete':False,'accepted':False,'acceptance_eligible':False,'compared_records':peers,'index':str(index_path),'index_sha256':sha(index_path),'definitions':str(defs_path),'definitions_sha256':sha(defs_path),'whole_candidate_read':records[rid],'candidate_attached_definitions_read':contexts[rid],'record_count':37,'compared_peer_count':36,'actual_split_pairs':raw['data']['pairs'],'actual_requests':raw['data']['requests'],'model':raw['data']['model'],'skipped':raw['data']['skipped'],'source_coverage':[{'statement':1,'source':'NFR-BDC-1101 supplied cached-read clause; REQ-BDC-1106 cached set','covered_by':rid+'.s1','analysis':'Local-store response without upstream wait, including unreachable bd, remains required for each cached read operation; forwarded operations are excluded by the attached cached-read set.'},{'statement':2,'source':'NFR-BDC-1101 supplied cached-write clause; REQ-BDC-1106 cached set','covered_by':rid+'.s2','analysis':'Local-store response without upstream wait, including unreachable bd, remains required for each cached write operation; 1108 owns admitted-write persistence and no-contact details.'}],'pair_readings':pair_readings,'model_leads_reviewed':leads,'findings':[],'no_findings':True,'pending_final_delta':['REQ-BDC-1120','REQ-BDC-1126','REQ-BDC-1123'],'raw_paths':{'dry_run':str(W/'dry-run.json'),'live':str(W/'crosscheck.json')},'review_method':'Read all37 complete imported objects and every attached term body. Classified all36record pairs manually; inspected all85 comparison results. Probabilities are leads, not acceptance thresholds. SnapshotV1 is complete; three owner-authorized peer replacements still require a final actual delta. No quality or record/definition changes performed.'}
(W/'cross-record-review.json').write_text(json.dumps(result,indent=2)+'\n')
(W/'v1-object-context-proof.json').write_text(json.dumps({'index_sha256':sha(index_path),'definitions_sha256':sha(defs_path),'objects':records,'contexts':contexts},indent=2)+'\n')
print('Saved V1 full36-peer review; no findings; final3-peer delta pending.')
