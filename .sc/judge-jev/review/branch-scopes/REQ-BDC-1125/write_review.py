# /// script
# dependencies = ["rdflib"]
# ///
import hashlib,json
from pathlib import Path
from rdflib import Graph,Namespace
p=Path('.sc/judge-jev/review/branch-scopes');w=p/'REQ-BDC-1125';rid='REQ-BDC-1125'
index=p/'index.json';defs=p/'definitions.ttl'
sha=lambda q:hashlib.sha256(Path(q).read_bytes()).hexdigest()
assert sha(index)=='5f905a2e54ec5add018c65a09b2f54474f6189315b372dccd26eaa044da410d1'
assert sha(defs)=='bb1fc06d696b4c8376eeb80b86e7c7fd59b9d884ca2a5bfc3832fdc3d957de42'
x=json.load(index.open());records={r['id']:r for r in x['requirements']+x['decisions']};assert len(records)==37
j=Namespace('urn:judge-jev:ontology#');repo=Namespace(x['metadata']['repository']+'#');g=Graph().parse(defs)
def context(g,rid):
 nodes=set()
 for a in g.subjects(j.record,repo[rid]):
  nodes.update(g.objects(a,j.definition));nodes.update(g.subjects(j.attachedTo,a))
 return sorted((str(g.value(d,j['term'])),str(g.value(d,j.text)),str(g.value(d,j.source))) for d in nodes)
oldw=Path('.sc/judge-jev/author/REQ-BDC-1125/rewrite-branch-scopes');old=json.load((oldw/'index.json').open());oldrec={r['id']:r for r in old['requirements']+old['decisions']}[rid]
assert oldrec==records[rid]
private=Graph().parse(oldw/'providers.ttl').parse(oldw/'definitions.ttl');assert context(private,rid)==context(g,rid)
raw=json.load((w/'crosscheck.json').open());assert raw['success'];d=raw['data'];assert d['skipped']==[]
peers=sorted(set(records)-{rid});assert set(e['partner'] for e in d['entries'])==set(peers)
readings={
'NFR-BDC-1101':('compatible','Client-to-configured-URL HTTP messages are distinct from daemon-to-bd waits. Cached operations can answer from the daemon local store without waiting for bd; the client contract does not make forwarded operations locally available.'),
'NFR-BDC-1102':('compatible','Cached-write durability and restart state belong to daemon storage. Client command arguments, emitted HTTP messages and JSON equality for the same state impose no competing persistence policy.'),
'NFR-BDC-1103':('compatible','Compatibility can be checked with controlled message capture and pinned recorded outputs. This record requires no sleeps, real-time dependency, race or load-driven test.'),
'REQ-BDC-1101':('compatible','The generated framework workspace may contain project command adapters. Requiring a bd-compatible client does not replace the sc-runtime daemon/config/logging/transport/storage ownership.'),
'REQ-BDC-1102':('compatible','Both use bd1.4.2. Peer fixes artifact provenance (schema, generated wire types and recorded JSON fixtures); candidate fixes the client observable interface/messages/output, with clear separate ownership.'),
'REQ-BDC-1103':('unrelated','Store schema names and excluded materialized column/migration do not constrain client command parsing or HTTP messages.'),
'REQ-BDC-1104':('compatible','The daemon implements the same pinned /v0 contract the client emits. Stock bd connect interoperability and bdc wire compatibility reinforce one protocol rather than define alternatives.'),
'REQ-BDC-1105':('compatible','Candidate selects the repository-configured Dolt branch; peer confines each mount to that branch and performs project validation. Default-branch mount alias and nondefault branch mounts coexist with configured base URLs.'),
'REQ-BDC-1106':('compatible','Candidate command set may use cached or forwarded operations; it does not promise all commands work offline. Cached tokens plus upstream tokens while reachable expose the server capabilities used by those HTTP messages.'),
'REQ-BDC-1107':('compatible refinement','Peer explicitly delegates the bd-compatible command set to1125. Peer owns availability alongside cache/daemon groups and stock-bd execution; candidate owns exact arguments, wire messages and JSON compatibility. The referenced availability overlap has clear ownership, not duplicate independent definitions.'),
'REQ-BDC-1108':('compatible','The client emits HTTP to the daemon; the daemon then commits admitted cached writes locally without contacting bd. These are different transport links, so client HTTP does not violate local completion.'),
'REQ-BDC-1109':('compatible','Outbox ordering/retry concerns stored downstream deliveries. Candidate supplies the frontend command protocol and does not mandate a competing outbox resend policy.'),
'REQ-BDC-1110':('compatible','Local server-side creation mints IDs and handles later collisions. Client create request compatibility does not require the client to mint, remap or replace those server IDs.'),
'REQ-BDC-1111':('compatible','Registered-scope retention belongs to daemon storage. JSON equality is conditional on the same state and does not require discarding retained rows or equating divergent cache/bd states.'),
'REQ-BDC-1112':('compatible','Server conflict rows and resolution choices do not alter the defined client command set or require a different HTTP protocol. Candidate adds no conflict-retention policy.'),
'REQ-BDC-1113':('unrelated','Configured server conflict-hook timing/input/failure isolation is independent of client command compatibility and does not require a client-side consumer hook.'),
'REQ-BDC-1114':('compatible','Ready and blocked are client commands whose results may be computed by the server from its controlled issue/dependency state. Candidate requires matching results for the same state, not materialized ready/blocked storage.'),
'REQ-BDC-1115':('unrelated','Backend trait methods and async/sync feature shape are implementation interfaces, not the frontend bd-compatible command protocol. No second trait or conflicting mode is mandated.'),
'REQ-BDC-1116':('compatible','Peer concerns daemon-to-bd CLI transport when no remote server is configured. Candidate concerns bdc-to-configured-daemon-or-bd-host HTTP; frontend HTTP does not force the daemon to use HTTP upstream.'),
'REQ-BDC-1117':('compatible','The daemon remote transport restriction and no bd-serve supervision are preserved. Candidate can target a daemon or an already configured bd host without starting/supervising a bd server.'),
'REQ-BDC-1118':('compatible','The Python package is a separate thin HTTP client. Candidate imposes no cache/store/sync logic in that package and does not require bdc to be implemented inside Python.'),
'REQ-BDC-1119':('compatible','MCP tools derive from typed administrative ops. The new bd-compatible frontend command set does not require every bd verb to become an MCP tool or replace the admin registry.'),
'REQ-BDC-1120':('unrelated at this pair','Candidate defines client messages/output, not server file-opening or response-source policy. Parent already owns the separate corpus correction limiting this file lifecycle to cached requests; a final peer delta is required before acceptance.'),
'REQ-BDC-1121':('compatible','The attached /v0 write definition excludes forwarded writes. Cached writes can create transactional after-edges without changing the client HTTP command interface; candidate does not enqueue forwarded operations.'),
'REQ-BDC-1122':('compatible','Revision rebasing is a downstream pending-outbox obligation after conflict resolution. Candidate compatibility neither changes expected-revision ownership nor requires unguarded entries to acquire guards.'),
'REQ-BDC-1123':('compatible','An admitted cached claim can succeed through the daemon while upstream bd is unreachable. JSON equality compares the same state/endpoint behavior; it does not require a disconnected direct bd host to have daemon availability. Parent has separately requested absent-upstream-row correction and final delta.'),
'REQ-BDC-1124':('compatible','Scope registration/removal belongs to the cache admin surface. Candidate says provide the compatible command set, not expose only that set; cache and daemon groups remain available under1107.'),
'REQ-BDC-1126':('compatible','Candidate frontend emits pinned /v0 messages. Peer selects unchanged forwarding, unavailable503 or undefined404 at the daemon; it does not require different client message formats. Parent validation-precedence rewrite must receive final peer delta.'),
'REQ-BDC-1127':('compatible','Forwarded writes execute at bd without local store/outbox entries. Frontend command compatibility imposes no local queuing or persistence on that path; JSON equality for the same state does not demand immediate cache refresh after forwarding.'),
'ADR-BDC-1101':('compatible','A fresh framework scaffold and reference-only old crates can support the required client protocol. Candidate does not require carrying any old beads-cache architecture.'),
'ADR-BDC-1102':('compatible','Client can use configured per-database default mounts or branch mounts through the same /v0 contract. The ADR retains the required default mount and stock-client support; it does not forbid branch-specific additional mounts.'),
'ADR-BDC-1103':('compatible','Cached operations retain local source-of-truth/outbox behavior and forwarded writes execute at bd. Candidate controls the frontend message/output layer and does not replace either server path.'),
'ADR-BDC-1104':('unrelated','Dolt-shaped server conflict preservation is independent of frontend command compatibility; same-state JSON equality does not require the cache and bd to agree while a conflict is open.'),
'ADR-BDC-1105':('compatible','ADR context and transport records scope its default CLI/remote HTTP choice to the daemon backend. Candidate frontend HTTP is a separate hop and introduces no supervised bd serve or Monty invocation of bd.'),
'ADR-BDC-1106':('compatible','Sharing/publishing async backend crates with a sync feature does not constrain the frontend to a different message protocol. Candidate does not force consumers to compile unused transports or create a second backend trait.'),
'ADR-BDC-1107':('unrelated','Consumer-neutral configured conflict notification is separate from compatible bd commands. Candidate includes no product consumer identity, shipped messaging hook or shell host behavior.'),
}
assert set(readings)==set(peers)
rows=[]
for peer in peers:
 r=records[peer];entries=[e for e in d['entries'] if e['partner']==peer]
 rows.append({'candidate':rid,'partner':peer,'classification':readings[peer][0],'finding':'none','reading':readings[peer][1],
  'whole_object_read':True,'attached_definitions_read':True,'peer_object_sha256':hashlib.sha256(json.dumps(r,sort_keys=True,separators=(',',':')).encode()).hexdigest(),
  'peer_normative_evidence': [s['text'] for s in r['requirement_statement']['statements']] if 'requirement_statement' in r else [r['decision']['text']],
  'definition_context':context(g,peer),'model_entry_count':len(entries),'highest_overlap_p':max(e['overlap_p'] for e in entries)})
source=json.load((oldw/'input.json').open())['source']
review={'record_id':rid,'snapshot':'V1','complete':True,'accepted':False,'acceptance_eligible':False,
 'index':str(index),'index_sha256':sha(index),'definitions':str(defs),'definitions_sha256':sha(defs),
 'compared_records':peers,'whole_record_count_read':37,'pair_readings':rows,'findings':[],
 'raw_paths':{'dry_run':str(w/'dry-run.json'),'live':str(w/'crosscheck.json')},
 'comparison':{'pairs':d['pairs'],'requests':d['requests'],'model':d.get('model'),'skipped':d['skipped']},
 'source_coverage':{'source':source,'obligations':[
  {'statement':1,'duty':'The bd-compatible command interface and bd1.4.2 arguments','evidence':'bd-compatible command set attached term preserves create --file;ready/update --claim;show/list/search/blocked/unclaim/heartbeat/close/reopen/delete;dep add/remove/list;comments add/list;label add/remove/list.','coverage':'complete'},
  {'statement':2,'duty':'Same bd1.4.2 /v0 messages, configured destination and repository-selected Dolt branch','evidence':'Configured base URL explicitly permits daemon or bd serve host; selected Dolt branch comes from repository .beads/ configuration.','coverage':'complete'},
  {'statement':3,'duty':'Matching --json output for the same state','evidence':'Equality is stated directly, without invented normalization or exemption.','coverage':'complete'}]},
 'candidate_object_and_quality_context_unchanged':True,
 'pending_final_delta':['REQ-BDC-1120','REQ-BDC-1126','REQ-BDC-1123'],
 'definition_observations_reported_to_parent':[
  {'term':'Dolt branch','records':['REQ-BDC-1105','REQ-BDC-1111','REQ-BDC-1124'],'observation':'Three provider IRIs define this exact term with compatible but differing text; the skill calls for one reused definition. No normative incompatibility classified for1125.','status':'reported; parent to consolidate/reverify contexts'},
  {'term':'registered scope','records':['REQ-BDC-1111','REQ-BDC-1124'],'observation':'Two provider IRIs have identical term/text and can be consolidated by metadata rebinding without a supplied term/text change.','status':'reported; parent integration'}],
 'review_note':'This completes V1 reading/comparisons, not final candidate acceptance. Known owner-authorized peer rewrites and shared-definition observations need final integration/delta review. No record, definition or quality evidence edited by this review.'}
(w/'cross-record-review.json').write_text(json.dumps(review,ensure_ascii=False,indent=2)+'\n')
print('V1 review complete:',len(rows),'peers,',d['pairs'],'split comparisons, no candidate normative findings; final delta pending')
