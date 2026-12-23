import json,hashlib
from pathlib import Path
root=Path.cwd();p=Path('.sc/judge-jev/review/branch-scopes');w=p/'REQ-BDC-1124';rid='REQ-BDC-1124'
read=lambda path:json.loads(Path(path).read_text());sha=lambda path:hashlib.sha256(Path(path).read_bytes()).hexdigest()
f=read(p/'freeze.json');assert sha(f['index'])==f['index_sha256'];assert sha(f['definitions'])==f['definitions_sha256']
x=read(p/'index.json');records={r['id']:r for r in x['requirements']+x['decisions']};peers=sorted(set(records)-{rid})
raw=read(w/'crosscheck.json');dry=read(w/'crosscheck-dry.json');assert raw['success'] and dry['success'];d=raw['data']
assert set(e['partner'] for e in d['entries'])==set(peers);assert len(peers)==36;assert not d['skipped'];assert d['pairs']==len(d['entries'])==84
readings={
'NFR-BDC-1101':('cached responsiveness','Registration/removal and guarded cleanup add no obligation to wait on bd before answering a cached request.'),
'NFR-BDC-1102':('crash durability and cleanup','1124 drops an unshared bead only after pending/open-conflict pins clear; it does not require deleting outbox write/history records or losing their preserved crash state. Current scope membership and durable write records are distinct.'),
'NFR-BDC-1103':('testability','Registration and cleanup predicates can be driven by controlled scope, outbox and conflict inputs; 1124 imposes no sleep, wall-clock or event-order dependency.'),
'REQ-BDC-1101':('runtime ownership','Scope lifecycle is application domain behavior; 1124 does not require replacing sc-runtime daemon, config, logging, transport or storage.'),
'REQ-BDC-1102':('bd pin and query vocabulary','The scope query set operates against pinned bd 1.4.2; registration metadata introduces no competing schema, wire-type or fixture provenance.'),
'REQ-BDC-1103':('scope metadata versus bd table schema','Registering named scopes does not require changing any pinned bd table/column name or storing is_blocked, and does not introduce a v3 migration.'),
'REQ-BDC-1104':('CLI administration versus bd wire API','1124 requires a CLI scope-removal command but does not require a new bd /v0 operation; it can coexist with the pinned bd wire API and stock-client handshake.'),
'REQ-BDC-1105':('Dolt database/branch identity','The registration name identifies db and Dolt branch consistently with branch-confined mount routing; default-branch mount aliases do not alter the explicit branch identity in scope names.'),
'REQ-BDC-1106':('capabilities versus scope administration','The bd /v0 capability set and registry scope metadata are different surfaces; 1124 does not invent a context capability token or alter online upstream capability discovery.'),
'REQ-BDC-1107':('CLI groups and scope removal','The bdc cache group provides a compatible location for the required scope-removal command. Removal is not added to the separate stock-bd-compatible command set.'),
'REQ-BDC-1108':('cached writes and cleanup pins','Cached /v0 writes retain their local commit/outbox atomicity. 1124 waits for pending/open-conflict pins to clear and makes no alternate local-write persistence path.'),
'REQ-BDC-1109':('delivery completion and cleanup','Scope removal does not bypass ordering or resend terminal entries. A pending entry continues to prevent bead cleanup until the delivery state changes under 1109.'),
'REQ-BDC-1110':('issue identifiers','Dropping an unshared finished bead is not remapping its identifier; registration names identify scopes rather than replacing issue IDs.'),
'REQ-BDC-1111':('scope acquisition, retention and release','1111 owns acquired-query/offline-closure retention while registered, bd-deletion handling and pending/open-conflict retention. 1124 owns registration names, CLI removal and release after removal. Both preserve pins; scope-query omission alone does not satisfy removal. The bd-deletion exception belongs to 1111 and is not prohibited by 1124.'),
'REQ-BDC-1112':('conflict retention','1124 explicitly prevents cleanup while an open conflict remains. Thus both versions stay available until resolution; post-resolution cleanup of an unshared bead does not contradict until-resolved retention.'),
'REQ-BDC-1113':('conflict hooks','Scope removal neither records nor resolves a conflict and does not suppress its configured hook. Open-conflict pins preserve the bead while unresolved.'),
'REQ-BDC-1114':('offline read inputs versus computed state','Scope metadata and stored issue/dependency inputs are not materialized ready/blocked answers; nothing in registration/removal requires such answer state to be stored.'),
'REQ-BDC-1115':('backend contract','The scope-lifecycle requirements do not redefine the shared backend trait, its async default or sync feature.'),
'REQ-BDC-1116':('default CLI transport','Scope queries can use the selected backend transport; a cache administration CLI command is not a requirement to replace the default bd CLI backend.'),
'REQ-BDC-1117':('remote transport','A registered scope does not require an unconfigured HTTP backend or a supervised bd serve process; remote selection constraints remain intact.'),
'REQ-BDC-1118':('component ownership','1124 assigns registration/storage/cleanup to the cache and requires a CLI command. It does not require the Python package to implement cache, store or sync logic; that package can remain a thin HTTP client.'),
'REQ-BDC-1119':('admin operations and MCP derivation','Scope administration can be a typed admin operation; if exposed as MCP tools those tools still derive from the registered typed list. 1124 requires no hand-written MCP tool.'),
'REQ-BDC-1120':('file handle versus bead lifecycle','Closing/reopening a per-database SQLite handle does not delete scope registrations or held beads. 1124 concerns membership/data cleanup, not whether a cached request opens a file. Cached-only qualification is a pending peer refresh, not an own-record conflict.'),
'REQ-BDC-1121':('pending after-edge dependencies','An entry blocked by an after-edge stays pending and therefore pins its bead under 1124. Scope removal does not require removing after-edges or sending an entry early.'),
'REQ-BDC-1122':('resolution and subsequent pending work','Resolving a conflict clears its conflict state but any later pending guarded entry still prevents cleanup. Revision chaining and eventual unshared-bead cleanup remain separate duties.'),
'REQ-BDC-1123':('refused claims and subsequent cleanup','The refused claim transitions its entry to resolved and refreshes its issue row; once no pending/conflict pin or other scope remains, ordinary scope cleanup may follow. 1124 does not create a conflict for a refused claim or change refusal handling. The absent-upstream-row peer fix is pending a final live delta.'),
'REQ-BDC-1125':('client commands and selected branch','The bd-compatible command set and its selected .beads/ branch can coexist with custom cache scope administration. A scope registration explicitly identifies its Dolt branch; 1124 does not change bd-compatible HTTP messages or JSON output.'),
'REQ-BDC-1126':('proxy routes versus administration','Scope registration/removal is not required to masquerade as an offered or undefined bd /v0 operation. Nothing in 1124 changes forwarding, offline 503, undefined 404 or validation ordering. The validation-precedence peer fix awaits final live comparison.'),
'REQ-BDC-1127':('forwarded effects versus scope pulls','Registry metadata and later pulls are not committing a forwarded write in its handler. Scope lifecycle does not require a forwarded write to enter the local outbox.'),
'ADR-BDC-1101':('platform origin','The new domain lifecycle is compatible with a fresh sc-runtime scaffold and does not carry old application architecture or phase D into it.'),
'ADR-BDC-1102':('mount layout','Database/branch/custom scope names coexist with the per-database mount and one-daemon topology; 1124 introduces no rival HTTP protocol or process-per-scope requirement.'),
'ADR-BDC-1103':('local truth and durable outbox','The cache remains the source for cached operations while work is held. Removing finished unshared data after registration removal does not forward a cached write or remove its outbox atomicity guarantee.'),
'ADR-BDC-1104':('Dolt-shaped conflicts','Open-conflict cleanup pins preserve both versions until resolution, including absent base for create collisions. No scope action requires fabricated base rows or last-writer-wins resolution.'),
'ADR-BDC-1105':('transport decision','1124 does not require HTTP-only delivery, starting a local server or calling bd through Monty; default CLI and configured remote HTTP remain possible.'),
'ADR-BDC-1106':('shared crates','The scope registry is application domain state, not a requirement to merge transport crates, make the backend sync-only or withhold publication from btit.'),
'ADR-BDC-1107':('consumer neutrality and notification','Scope registration/removal introduces no product hook script, consumer-specific command or messaging requirement. Existing configured hooks remain independent of scope cleanup.'),
}
assert set(readings)==set(peers)
pair=[]
for peer in peers:
 r=records[peer];concern,disposition=readings[peer]
 clauses=([s['text'] for s in r['requirement_statement']['statements']] if 'requirement_statement' in r else [r['decision']['text']])
 pair.append({'candidate':rid,'peer':peer,'shared_concern':concern,'peer_imported_clauses':clauses,'finding':'none','disposition':disposition,'whole_record_and_attached_definitions_read':True})
source=read('.sc/judge-jev/author/REQ-BDC-1124/rewrite-branch-scopes/input.json')
result={
 'record_id':rid,'snapshot':'frozen V1','complete':True,'accepted':False,'acceptance_eligible':False,
 'compared_records':peers,'compared_peer_count':36,'index':f['index'],'index_sha256':f['index_sha256'],'definitions':f['definitions'],'definitions_sha256':f['definitions_sha256'],
 'whole_records_read':37,'attached_definition_contexts_read':37,'pair_readings':pair,
 'source_coverage':[
 {'source_clause':1,'candidate_statement':1,'evidence':source['source']['clause'],'coverage':'Composite db@branch/custom name and associated bd query set are explicit; name-format definition expands all three fields.'},
 {'source_clause':2,'candidate_statement':2,'coverage':'A CLI command removes registered scope metadata; no command spelling absent from the source was invented.'},
 {'source_clause':3,'candidate_statement':3,'coverage':'After removal, every formerly held bead becomes eligible for cleanup only after pending/outbox and open-conflict guards clear and no other registered scope holds it.'},
 ],
 'findings':[],
 'model_leads':[
 {'peer':'REQ-BDC-1112.s2','restriction_probability_sum':0.53,'disposition':'False restriction lead: open-conflict guard in candidate explicitly prevents removing unresolved conflict versions.'},
 {'peer':'REQ-BDC-1118.s2','restriction_probability_sum':0.92,'disposition':'Different subject/component: candidate assigns domain state to cache, not Python package. A thin HTTP Python client satisfies both.'},
 ],
 'definition_observations':[{'term':'registered scope','status':'semantically aligned','observation':'Two provider IRIs carry identical term/text/source; parent notified. No conflicting meaning or behavioral finding is inferred.'}],
 'raw_paths':{'dry_run':str(w/'crosscheck-dry.json'),'actual':str(w/'crosscheck.json')},
 'actual_comparisons':{'pairs':d['pairs'],'requests':d['requests'],'skipped':d['skipped'],'model':d['model']},
 'pending_final_delta_peers':['REQ-BDC-1120','REQ-BDC-1126','REQ-BDC-1123'],
 'acceptance_note':'Full V1 review complete with no new findings. Parent will refresh the three owner-authorized peer changes on the final freeze before acceptance. No quality rerun or source edit was made.',
}
(w/'cross-record-review.json').write_text(json.dumps(result,indent=2)+'\n')
print('Wrote V1 complete review:36peers,84actualcomparisons,11requests,no unresolved own findings')
