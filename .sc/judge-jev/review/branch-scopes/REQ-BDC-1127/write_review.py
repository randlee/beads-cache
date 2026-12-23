import json,hashlib
from pathlib import Path
B=Path('.sc/judge-jev/review/branch-scopes');W=B/'REQ-BDC-1127'
def read(p):return json.loads(Path(p).read_text())
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
f=read(B/'freeze.json');idx=read(B/'index.json');raw=read(W/'crosscheck.json');defs=read(B/'definitions-by-record.json')['by_record']
notes={
'NFR-BDC-1101':'The no-wait guarantee applies only to cached read/write operations. Forwarded writes are outside that defined set and may wait for bd; 1127 prohibits their local persistence without weakening cached responsiveness.',
'NFR-BDC-1102':'Crash retention is limited to acknowledged cached writes and existing outbox entries. A forwarded write creates neither local commit nor outbox entry, so no such durability duty is triggered.',
'NFR-BDC-1103':'Controlled-input deterministic tests can test both 1127 prohibitions; 1127 requires no scheduling, time or load dependency.',
'REQ-BDC-1101':'Workspace/runtime-service provenance is independent of whether an individual forwarded write is locally persisted. Framework storage can implement the cached path while the forwarded path bypasses it.',
'REQ-BDC-1102':'Pinned schema, wire-type and fixture provenance does not require every HTTP request to create a local row or outbox entry.',
'REQ-BDC-1103':'Schema shape and excluded migrations/materialized column constrain the store, while 1127 constrains which write requests may use it. Both can hold.',
'REQ-BDC-1104':'The daemon can follow bd wire contracts and accept stock clients while sending uncached writes to bd without local persistence.',
'REQ-BDC-1105':'Branch confinement and project checks apply to the addressed request without requiring a local commit. Forwarding must preserve the selected branch; 1127 does not relax checks or mount isolation.',
'REQ-BDC-1106':'Capability advertisement distinguishes cached operation tokens from bd-reported online tokens. Advertising an offered uncached write does not make that write cached or locally durable.',
'REQ-BDC-1107':'CLI surface and stock-client interoperability do not prescribe local persistence for uncached operations. Such commands can obtain their results from bd through the daemon.',
'REQ-BDC-1108':'Its three duties explicitly say admitted cached /v0 write. The forwarded-write definition refers to an operation the daemon does not cache. The sets are disjoint; commit/outbox insertion remains mandatory only for admitted cached writes.',
'REQ-BDC-1109':'Delivery ordering/retry governs stored outbox entries. A forwarded write is never queued, so it is not a candidate for pusher order or retry. Existing cached entries remain governed by 1109.',
'REQ-BDC-1110':'Local ID minting/collision handling applies to locally created issues. An uncached write sent to bd does not become a local create through 1127.',
'REQ-BDC-1111':'Pull storage and scope retention are distinct events from handling a forwarded write. Pull may later store the resulting bd row. Owner clarification 01MAGPF5YGYT7A39GFT4BC1G2Q at abec669 classifies the pull sentence as rationale only, already covered by ordinary pull1111; no third duty or independent refresh is inferred.',
'REQ-BDC-1112':'Attached conflict definition concerns rejection of a local write/expected revision, including local create collisions. Not committing or queueing a forwarded write does not discard an existing local conflict or prohibit its stored versions.',
'REQ-BDC-1113':'Configured hook execution for recorded local conflicts does not require forwarded writes to be locally committed or queued.',
'REQ-BDC-1114':'Computing ready/blocked at read time neither commits nor queues a forwarded write. Later ordinary pull can change input rows without materializing ready/blocked.',
'REQ-BDC-1115':'The async backend interface and feature-gated blocking variant do not prescribe local persistence for an uncached HTTP operation.',
'REQ-BDC-1116':'The default CLI backend transport can carry operations to bd independently of cached persistence. 1127 neither changes backend selection nor makes the Python client own persistence.',
'REQ-BDC-1117':'The remote HTTP backend and no-supervision rule permit forwarding without local persistence; 1127 does not alter the configured-URL selection condition.',
'REQ-BDC-1118':'The Python package is a thin HTTP client and owns no cache/store/sync logic. 1127 constrains daemon write handling, not Python implementation ownership. Neither requires the other to implement persistence.',
'REQ-BDC-1119':'MCP generation provenance is independent of local write admission. Generated admin operations can coexist with the forwarded-path exclusion.',
'REQ-BDC-1120':'Opening/reopening/closing a database file does not itself commit a forwarded write or insert an outbox entry, so the 1127 pair is compatible. Its unqualified S4 answered-from-file wording raises a separate 1120-versus-1126 response-origin question, escalated as context finding C1.',
'REQ-BDC-1121':'The attached canonical /v0 write definition now explicitly means an admitted cached write and excludes forwarded writes. After-edge insertion therefore cannot demand an outbox entry for 1127 forwarded writes. Existing after-edge pending semantics remain intact.',
'REQ-BDC-1122':'Conflict resolution mutates an existing cached-write outbox entry and rebases later guarded entries. This is not queueing a forwarded write and does not conflict with 1127.',
'REQ-BDC-1123':'The admitted-claim definition refers to the canonical admitted cached /v0 write. Cached offline claims retain local/outbox treatment; forwarded writes are excluded, so their prohibition does not negate offline claim success or resolution.',
'REQ-BDC-1124':'Scope registration/removal governs acquired rows and their pending-work pins. A forwarded write creates no new outbox pin, while pre-existing pending work/conflicts and another registered scope still prevent removal.',
'REQ-BDC-1125':'The bd-compatible client sends selected-branch messages and matches bd JSON results. It does not require the daemon to store every resulting forwarded write, so result compatibility and persistence exclusion can both hold.',
'REQ-BDC-1126':'1126 owns request forwarding and the response/error policy; 1127 owns the two excluded local persistence effects of a forwarded write. The source deliberately split these concerns, with no duplicated normative statement. Undefined/offline uncached requests are not forwarded writes under 1127.',
'ADR-BDC-1101':'Scaffold regeneration and framework ownership do not require an uncached request to use local persistence.',
'ADR-BDC-1102':'bd wire compatibility and per-database daemon mounts do not require locally persisting forwarded writes. 1127 preserves the protocol/mount architecture.',
'ADR-BDC-1103':'The decision explicitly limits local truth and transactional outbox to cached operations, and delegates forwarded no-local-commit/no-outbox behavior to 1127. This is compatible architecture-to-requirement refinement with clear ownership, not an unresolved duplicate.',
'ADR-BDC-1104':'The conflict model preserves two-sided local changes. A forwarded write outside the local commit/outbox path does not create such a local change or authorize discarding an existing conflict.',
'ADR-BDC-1105':'Transport selection and process-supervision boundaries do not require local commit/queuing of a forwarded write. The rationale that cache hides CLI latency describes cached operations in the updated local-truth architecture; it adds no persistence obligation for forwarded operations.',
'ADR-BDC-1106':'Shared crate publication/trait architecture does not require cached handling of every backend operation. Forwarded write persistence can be excluded without changing crate ownership.',
'ADR-BDC-1107':'Consumer-neutral conflict hook configuration does not require forwarding to create a local write/outbox entry or a conflict; existing recorded conflicts retain hook behavior.'
}
allobj={r['id']:r for r in idx['requirements']+idx['decisions']};peers=set(allobj)-{'REQ-BDC-1127'}
assert set(notes)==peers=={e['partner'] for e in raw['data']['entries']}
assert raw['success'] and not raw['data']['dry_run'] and not raw['data']['skipped']
for name in ['index','definitions']:assert sha(f[name])==f[name+'_sha256']
readings=[]
for rid in sorted(peers):
 entries=[e for e in raw['data']['entries'] if e['partner']==rid]
 readings.append({'pair':['REQ-BDC-1127',rid], 'complete_imported_object_read':True,'attached_definitions_read':True,'definition_terms':[t for t,_ in defs[rid]],'split_comparisons':len(entries),'classification':'compatible','status':'resolved','resolution':notes[rid]})
report={
 'record_id':'REQ-BDC-1127','complete':True,'accepted':False,'acceptance_owner':'parent corpus review',
 'review_outcome':'target pairs compatible; separate corpus context conflict escalated',
 'compared_records':36,'compared_record_ids':sorted(peers),'imported_objects_read':37,
 'index':f['index'],'index_sha256':f['index_sha256'],'definitions':f['definitions'],'definitions_sha256':f['definitions_sha256'],
 'definition_context_export':str(B/'definitions-by-record.json'),
 'definition_context_reading':{'complete':True,'records':37,'attached_term_bodies':293,'unique_term_body_pairs':149,'graph_export_equality_verified':True,'method':'Read every nonempty field of all complete imported objects and every exported attached term body; verified both supported attachment encodings from the frozen TTL against that export.'},
 'actual_crosscheck':{'path':str(W/'crosscheck.json'),'success':True,'dry_run':False,'split':True,'against_all':True,'pairs':raw['data']['pairs'],'requests':raw['data']['requests'],'entries':len(raw['data']['entries']),'skipped':[],'model':raw['data']['model'],'definitions_flag_used':False},
 'dry_run':str(W/'dry-run.json'),'target_findings':[],
 'findings':[{'id':'C1','kind':'conflict','pair':['REQ-BDC-1120','REQ-BDC-1126'],'scope':'corpus context; not a REQ-BDC-1127 pair','source':{'index':f['index'],'left_statement':4,'left_text':allobj['REQ-BDC-1120']['requirement_statement']['statements'][3]['text'],'right_statement':1,'right_text':allobj['REQ-BDC-1126']['requirement_statement']['statements'][0]['text'],'definitions':'1120 has Dolt database, SQLite file and data directory definitions only; no cached-request limitation. 1126 offered uncached request excludes the cached operation sets.'},'status':'unresolved-escalated','resolution':'Parent notified: when an online uncached request addresses a database after SQLite idle closure, 1120 S4 requires an answer from reopened SQLite while 1126 S1 requires bd response. No cached-only qualification is inferred. Await source ruling/owner-assigned correction; no record or definitions edited.'}],
 'source_coverage':{'complete':True,'source_input':'.sc/judge-jev/author/REQ-BDC-1127/rewrite-branch-scopes/input.json','concern':'What a forwarded write leaves in the cache','statement_limit':2,'duties':[{'source':'A write forwarded under REQ-BDC-1126 is not committed to the local store.','statement':1,'status':'covered'},{'source':'A write forwarded under REQ-BDC-1126 is not queued in the outbox.','statement':2,'status':'covered'}],'rationale_only':{'text':'The forwarded write effect reaches the cache through ordinary pull REQ-BDC-1111.','authority_message':'01MAGPF5YGYT7A39GFT4BC1G2Q','source_commit':'abec669','classification':'Explicit owner/architect rationale only; not a new refresh obligation. No omission or hidden third duty.'},'uncovered_obligations':[]},
 'pair_readings':readings,
 'model_lead_dispositions':[{'pair':['REQ-BDC-1127','ADR-BDC-1103'],'overlap_p':0.85,'compatible_p':0.8,'status':'resolved-compatible-refinement','resolution':notes['ADR-BDC-1103']},{'pair':['REQ-BDC-1127','REQ-BDC-1108'],'lead':'Opposite commit/outbox wording','status':'resolved-disjoint-operation-sets','resolution':notes['REQ-BDC-1108']},{'pair':['REQ-BDC-1127','REQ-BDC-1121'],'lead':'For each /v0 write after-edge language','status':'resolved-canonical-context','resolution':notes['REQ-BDC-1121']}],
 'review_boundaries':{'quality_repeated':False,'records_edited':False,'definitions_edited':False,'commit_created':False,'beads_changed':False}
}
(W/'cross-record-review.json').write_text(json.dumps(report,indent=2)+'\n')
print('Saved cross-record-review.json:',len(readings),'peer readings;',len(report['findings']),'escalated context finding; zero target findings.')
