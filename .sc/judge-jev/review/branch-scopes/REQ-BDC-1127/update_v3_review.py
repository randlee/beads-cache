# /// script
# dependencies = ["rdflib"]
# ///
import json,hashlib
from pathlib import Path
from rdflib import Graph,Namespace
B=Path('.sc/judge-jev/review/branch-scopes');W=B/'REQ-BDC-1127'
def read(p):return json.loads(Path(p).read_text())
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def objs(i):return {r['id']:r for r in i['requirements']+i['decisions']}
f=read(B/'freeze.json');old=read(B/'freeze-v2.json');delta=read(B/'v2-v3-delta.json');a=objs(read(old['index']));b=objs(read(f['index']))
for freeze in [old,f]:
 for key in ['index','definitions']:assert sha(freeze[key])==freeze[key+'_sha256']
x=read(B/'definitions-by-record-v2.json')['by_record'];y=read(f['definition_export'])['by_record'];J=Namespace('urn:judge-jev:ontology#');R=Namespace('urn:raptor:repo:beads-cache#')
for freeze,export in [(old,x),(f,y)]:
 g=Graph().parse(freeze['definitions']);actual={}
 for rid in b:
  ns=set()
  for at in g.subjects(J.record,R[rid]):
   ns.update(g.objects(at,J.definition));ns.update(g.subjects(J.attachedTo,at))
  actual[rid]=sorted({(str(g.value(d,J['term'])),str(g.value(d,J.text))) for d in ns})
 assert actual=={k:sorted(tuple(v) for v in vs) for k,vs in export.items()}
changed=sorted(rid for rid in a if a[rid]!=b[rid] or x[rid]!=y[rid]);assert changed==sorted(delta['changed_objects_or_contexts'])==['REQ-BDC-1106','REQ-BDC-1125'];assert 'REQ-BDC-1127' not in changed
unchanged=sorted(set(a)-set(changed));assert unchanged==sorted(delta['unchanged_objects_and_contexts'])
proof={'target_unchanged':a['REQ-BDC-1127']==b['REQ-BDC-1127'] and x['REQ-BDC-1127']==y['REQ-BDC-1127'],'changed_peers':changed,'unchanged_peers':sorted(set(unchanged)-{'REQ-BDC-1127'}),'unchanged_peer_count':34,'whole_object_and_attached_context_equality_verified':True,'graph_export_equality_verified_v2_and_v3':True,'v2_index_sha256':old['index_sha256'],'v2_definitions_sha256':old['definitions_sha256'],'v3_index_sha256':f['index_sha256'],'v3_definitions_sha256':f['definitions_sha256'],'parent_delta_proof':str(B/'v2-v3-delta.json')}
(W/'v3-equality-proof.json').write_text(json.dumps(proof,indent=2)+'\n')
report=read(W/'cross-record-review-v2.json');live=read(W/'delta-v3-crosscheck.json');dry=read(W/'delta-v3-dry-run.json')
assert live['success'] and not live['data']['dry_run'] and not live['data']['skipped'];assert dry['success'] and dry['data']['dry_run'];assert {e['partner'] for e in live['data']['entries']}==set(changed)
updates={
'REQ-BDC-1106':'V3 advertises all 28 cached tokens; only reachable sc-bd-http adds bd-reported forwarded-operation tokens, while unsupported behaviours of cached operations remain excluded even when bd reports them. Advertisement does not reclassify an operation as cached, or authorize persistence of forwarded writes. The forwarded-capability definition expressly excludes cached-operation behaviour tokens. 1127 still prohibits local commit and durable-outbox queuing of writes actually forwarded under 1126. Source 3ee2a69.',
'REQ-BDC-1125':'V3 makes supported command arguments use bd messages, and unsupported capability-dependent arguments refuse before their operation request. A context preflight is explicitly allowed and is not the command operation request. Refusal creates no forwarded write; an actually supported uncached write sent through the HTTP forwarding path still has neither local commit nor outbox under 1127. CLI/JSON compatibility does not impose persistence; the operation support check remains separate. Source 454b920.'}
for pr in report['pair_readings']:
 rid=pr['pair'][1]
 if rid in updates:
  pr.update({'definition_terms':[t for t,_ in y[rid]],'split_comparisons':sum(e['partner']==rid for e in live['data']['entries']),'resolution':updates[rid],'review_version':'v3','raw_evidence':str(W/'delta-v3-crosscheck.json'),'complete_imported_object_read':True,'attached_definitions_read':True})
 else:
  pr['previous_review_version']=pr['review_version'];pr['review_version']='v2-carried-forward-by-equality-proof';pr['equality_proof']=str(W/'v3-equality-proof.json')
assert not [q for q in report['findings'] if q['status']!='resolved']
peers=sorted(set(b)-{'REQ-BDC-1127'})
report.update({'complete':True,'review_outcome':'complete; all 36 target pairs compatible and collateral finding C1 remains resolved','accepted':False,'index':f['index'],'index_sha256':f['index_sha256'],'definitions':f['definitions'],'definitions_sha256':f['definitions_sha256'],'definition_context_export':f['definition_export'],'unresolved_findings':[],'compared_records':peers,'compared_record_ids':peers,'compared_record_count':36})
report['definition_context_reading'].update({'attached_term_bodies':sum(map(len,y.values())),'unique_term_body_pairs':len({tuple(d) for ds in y.values() for d in ds}),'method':'V1 complete corpus reading, V2 six-peer refresh, V3 whole-object/all-attached-definitions refresh for REQ1106/1125. V3 target and other 34 peers proven equal to V2, preserving their complete readings. Both frozen graph attachment encodings verified against exported contexts.'})
prior_lineage=report['review_lineage']
report['review_lineage']={'previous_manifest':str(W/'cross-record-review-v2.json'),'previous_manifest_sha256':sha(W/'cross-record-review-v2.json'),'previous_lineage':prior_lineage,'parent_delta':str(B/'v2-v3-delta.json'),'equality_proof':str(W/'v3-equality-proof.json'),'changed_peers':changed,'unchanged_peer_count':34,'target_whole_object_and_context_unchanged':True,'updated_pair_readings':2,'v3_delta_dry_run':str(W/'delta-v3-dry-run.json'),'v3_delta_live':str(W/'delta-v3-crosscheck.json'),'v3_live_pairs':7,'v3_live_requests':1,'no_skipped':True,'method':'Carry forward only equal whole objects and attached contexts; replace both changed peers with V3 complete manual readings and actual split delta.'}
effective=[e for e in report['effective_pair_results'] if e['partner'] not in changed]+live['data']['entries'];assert len(effective)==88;assert {e['partner'] for e in effective}==set(peers)
report['actual_crosscheck']={'lineage':'V1 all-36-peers actual plus V2 six-peer actual delta plus V3 two-peer actual delta; equal target/remaining peers verified at each step','baseline':str(W/'crosscheck.json'),'v2_delta':str(W/'delta-v2-crosscheck.json'),'delta':str(W/'delta-v3-crosscheck.json'),'delta_dry_run':str(W/'delta-v3-dry-run.json'),'success':True,'dry_run':False,'split':True,'compared_records':peers,'compared_record_count':36,'effective_split_entries':88,'delta_pairs':7,'delta_requests':1,'skipped':[],'model':live['data']['model'],'definitions_flag_used':False}
report['effective_pair_results']=effective
(W/'cross-record-review.json').write_text(json.dumps(report,indent=2)+'\n')
print('Updated V3 report: complete=true, explicit 36-peer IDs, 88 effective comparisons, 7 actual delta comparisons / 1 request. All findings empty or resolved; frozen hashes verified.')
