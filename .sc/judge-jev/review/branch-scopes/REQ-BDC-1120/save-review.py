# /// script
# dependencies = ["rdflib"]
# ///
import json,hashlib
from pathlib import Path
from rdflib import Graph,Namespace,RDF
W=Path('.sc/judge-jev/review/branch-scopes');R=W/'REQ-BDC-1120';JJ=Namespace('urn:judge-jev:ontology#')
I=W/'index-v2.json';D=W/'definitions-v2.ttl';ix=json.loads(I.read_text());records=ix['requirements']+ix['decisions'];by={r['id']:r for r in records};export=json.loads((W/'definitions-by-record-v2.json').read_text())['by_record'];g=Graph().parse(D)
resolved={r:[] for r in by}
for a in g.subjects(RDF.type,JJ.Attachment):
 rec=str(g.value(a,JJ.record)).rsplit('#',1)[-1]
 if rec not in resolved:continue
 defs=set(g.subjects(JJ.attachedTo,a))|set(g.objects(a,JJ.definition))
 for d in defs:resolved[rec].append([str(g.value(d,JJ['term'])),str(g.value(d,JJ.text))])
resolved={r:sorted(set(tuple(v) for v in vals)) for r,vals in resolved.items()}
assert all(resolved[r]==[tuple(v) for v in export[r]] for r in by)
actual=json.loads((R/'actual.json').read_text());assert actual['success'];data=actual['data'];peers=sorted(set(by)-{'REQ-BDC-1120'});assert sorted(set(e['partner'] for e in data['entries']))==peers;assert not data['skipped']
notes={
'NFR-BDC-1101':'Cached answers come from local store without waiting on bd; opening/reopening the mount file supplies that local store and does not wait on bd. The response obligation is owned here, not duplicated by1120.',
'NFR-BDC-1102':'Closing a SQLite handle after idle does not delete durable acknowledged writes/outbox states; reopening and restart preserve them.1120 imposes no durability exception.',
'NFR-BDC-1103':'One-hour idle lifecycle is product behavior tested by controlled clock inputs;1120 acceptance explicitly uses controlled time, not sleeps.',
'REQ-BDC-1101':'Runtime storage/daemon ownership by sc-runtime is compatible with specifying application file lifecycle behavior through that runtime.',
'REQ-BDC-1102':'Pinned schema and protocol provenance do not constrain count or lifecycle of files.',
'REQ-BDC-1103':'Each mount file can hold the required v74-shaped schema without is_blocked;1120 changes no schema/migration rule.',
'REQ-BDC-1104':'Protocol conformance and stock client acceptance coexist with lazy opening of the local file for cached operations.',
'REQ-BDC-1105':'A logical mount denotes database plus Dolt branch. Distinct such mounts receive distinct files; default-branch URL alias remains the same logical database/branch mount and need not introduce a second file.',
'REQ-BDC-1106':'Cached operation boundary used for file triggers comes from the exact cached read/write definitions of1106; online advertisement of extra bd tokens does not turn forwarded operations into cached triggers.',
'REQ-BDC-1107':'CLI groups and stock client command availability impose no competing file-lifecycle rule.',
'REQ-BDC-1108':'Cached local writes/outbox atomic transactions can use the mount file opened for the request. Neither record requires contacting bd or queuing a forwarded request.',
'REQ-BDC-1109':'Outbox ordering/retry/state rules concern delivery of durable records, not mandatory continuously open handles; idle closing neither confirms nor resolves nor discards entries.',
'REQ-BDC-1110':'Local ID minting/create collisions are unaffected by file ownership and idle handle closure.',
'REQ-BDC-1111':'Per-scope bead retention survives closing a file handle.1120 does not delete rows or change scope membership/pending-work protection.',
'REQ-BDC-1112':'Conflict rows/versions remain persisted when a file handle closes; reopening does not resolve or discard a conflict.',
'REQ-BDC-1113':'Configured conflict hook execution and continued delivery are independent of which cached requests trigger local file lifecycle.',
'REQ-BDC-1114':'Read-time ready/blocked calculations use persisted issue/dependency rows after file opening; idle closing is not forbidden materialized ready state.',
'REQ-BDC-1115':'Async/default and feature-gated backend trait shape does not set local SQLite file ownership/lifecycle.',
'REQ-BDC-1116':'CLI upstream transport for synchronization is separate from local cached-operation file lifecycle.',
'REQ-BDC-1117':'HTTP upstream selection and prohibition on supervising bd serve do not prevent managing a local SQLite file.',
'REQ-BDC-1118':'Python package is HTTP-only and contains no store logic.1120 assigns file behavior to the cache, not to that client package; model restriction lead is a component-ownership false positive.',
'REQ-BDC-1119':'MCP tool generation provenance does not constrain file lifecycle, and1120 requires no handwritten tool.',
'REQ-BDC-1121':'Atomic after-edges are persisted in the same local transaction as cached writes; idle closure does not drop edges or relax prerequisites.',
'REQ-BDC-1122':'Resolved-state changes and guarded-entry rebasing modify stored data independently of file-handle idle closure; no conflicting trigger or retention duty.',
'REQ-BDC-1123':'Admitted offline claims use the local cached file; subsequent refusal resolves/replaces/removes rows according to1123 without requiring file destruction or permanent opening.',
'REQ-BDC-1124':'Scope register/remove controls retained beads, not deletion of the mount file. A branch mount may hold multiple scopes in its own file.',
'REQ-BDC-1125':'Client command messages target configured branch; daemon cached requests select that branch mount file. A direct bd-host URL does not require bdc itself to own a SQLite file.',
'REQ-BDC-1126':'Offered uncached requests are forwarded only under HTTP/reachable validation conditions; they do not belong to cached operation trigger set.1120 no longer requires answering all requests from a reopened file. Old universal-response conflict is resolved by source cfdad44/fb25b75.',
'REQ-BDC-1127':'Forwarded writes neither commit locally nor queue outbox entries;1120 excludes them as opening/idle/reopening events. Ordinary later pull persistence remains a separate synchronization path.',
'ADR-BDC-1101':'Regenerated sc-runtime platform can provide the storage services through which mount file lifecycle is implemented; no inherited application design required.',
'ADR-BDC-1102':'One process serving per-database default mounts remains compatible with one logical file for each database-and-branch mount; additional branch mount aliases do not create competing per-process/file counts.',
'ADR-BDC-1103':'Local source of truth and durable outbox apply to cached operations. Lazy file opening/idle closing preserves persistent contents; forwarded writes remain external.',
'ADR-BDC-1104':'Dolt-shaped conflict rows retained until resolved persist in mount files across handle closure.',
'ADR-BDC-1105':'CLI MVP/HTTP forwarding choice affects upstream calls, while only cached requests drive local file lifecycle; uncached CLI requests return unavailable without opening a file.',
'ADR-BDC-1106':'Shared backend crates and async trait publication boundaries concern transport API rather than application-local mount file lifecycle.',
'ADR-BDC-1107':'Consumer-neutral configured conflict hooks do not compete with file lifecycle;1120 adds no notification or consumer-specific product behavior.'}
assert sorted(notes)==peers
source=json.loads(Path('.sc/judge-jev/author/REQ-BDC-1120/rewrite-branch-scopes/input.json').read_text())['source']
manifest={'record_id':'REQ-BDC-1120','complete':True,'accepted':False,'comparison_complete':True,'outcome':'no unresolved findings','compared_records':peers,'index':str(I),'index_sha256':hashlib.sha256(I.read_bytes()).hexdigest(),'definitions':str(D),'definitions_sha256':hashlib.sha256(D.read_bytes()).hexdigest(),'whole_records_read':sorted(by),'definitions_read':{'unique_term_bodies':len(set(v for rows in resolved.values() for v in rows)),'attached_term_bodies':sum(map(len,resolved.values())),'attachment_export_verified_against_ttl':True,'export':str(W/'definitions-by-record-v2.json')},'live_crosscheck':{'pairs':data['pairs'],'requests':data['requests'],'skipped':data['skipped'],'model':data.get('model'),'raw':str(R/'actual.json'),'dry_run':str(R/'dry-run.json')},'pair_readings':[{'candidate':'REQ-BDC-1120','peer':r,'classification':'compatible','finding':'none','reason':notes[r],'whole_peer_object_and_attached_terms_read':True} for r in peers],'source_coverage':{'source':source,'owner_correction':'fb25b75, ATM01MAGQDMDFT445YZMKJJHAW9PF','clauses':[{'clause':1,'covered_by':'REQ-BDC-1120.s1','duty':'Distinct SQLite file per database+branch mount in data directory.'},{'clause':2,'covered_by':'REQ-BDC-1120.s2','duty':'Open on first cached request.'},{'clause':3,'covered_by':'REQ-BDC-1120.s3','duty':'Close after1hour without cached requests.'},{'clause':4,'covered_by':'REQ-BDC-1120.s4','duty':'Reopen closed file on cached request.'}],'scope_note':'cached operation attached definition explicitly excludes forwarded requests from all lifecycle triggering events.','rationale':'Answering from local store is NFR-BDC-1101 responsibility; expressly nonnormative in1120 source.'},'findings':[{'id':'1120-1126-prior-response-conflict','kind':'conflict','pair':['REQ-BDC-1120','REQ-BDC-1126'],'source':'Owner cfdad44 and fb25b75 corrected1120 brief; prior1120 universal response-from-file clause conflicted with online forwarding.','status':'resolved','resolution':'Final1120.s2-s4 refer only to cached operation requests; response-from-store moved to rationale underNFR1101, forwarded requests do not drive file lifecycle.'}],'probability_leads':[{'pair':['REQ-BDC-1120','REQ-BDC-1118.s2'],'restriction_sum':0.91,'status':'dismissed','reason':notes['REQ-BDC-1118']}],'raw_evidence_paths':[str(R/'dry-run.json'),str(R/'actual.json'),str(R/'actual.stderr'),str(W/'definitions-by-record-v2.json')],'record_access':'All37 full imported JSON objects and all149 unique attached term bodies manually read; no record Markdown read for review.'}
(R/'cross-record-review.json').write_text(json.dumps(manifest,indent=2)+'\n');print('Saved36peer manifest;84pairs,11requests,306attachments149unique;resolved prior conflict,no unresolved findings')
