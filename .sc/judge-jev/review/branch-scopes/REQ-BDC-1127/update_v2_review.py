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
f=read(B/'freeze.json');old=read(B/'freeze-v1.json');delta=read(B/'v1-v2-delta.json')
for freeze in [old,f]:
 for key in ['index','definitions']:assert sha(freeze[key])==freeze[key+'_sha256']
a=objs(read(old['index']));b=objs(read(f['index']))
x=read(B/'definitions-by-record.json')['by_record'];y=read(f['definition_export'])['by_record']
J=Namespace('urn:judge-jev:ontology#');R=Namespace('urn:raptor:repo:beads-cache#')
for freeze,export in [(old,x),(f,y)]:
 g=Graph().parse(freeze['definitions']);actual={}
 for rid in b:
  ns=set()
  for at in g.subjects(J.record,R[rid]):
   ns.update(g.objects(at,J.definition));ns.update(g.subjects(J.attachedTo,at))
  actual[rid]=sorted({(str(g.value(d,J['term'])),str(g.value(d,J.text))) for d in ns})
 assert actual=={k:sorted(tuple(v) for v in vs) for k,vs in export.items()}
changed=sorted(rid for rid in a if a[rid]!=b[rid] or x[rid]!=y[rid]);assert changed==sorted(delta['changed_objects_or_contexts']);assert 'REQ-BDC-1127' not in changed
unchanged=sorted(set(a)-set(changed));assert unchanged==sorted(delta['unchanged_objects_and_contexts'])
proof={'target_unchanged':a['REQ-BDC-1127']==b['REQ-BDC-1127'] and x['REQ-BDC-1127']==y['REQ-BDC-1127'],'changed_peers':changed,'unchanged_peers':sorted(set(unchanged)-{'REQ-BDC-1127'}),'unchanged_peer_count':30,'whole_object_and_attached_context_equality_verified':True,'graph_export_equality_verified_v1_and_v2':True,'v1_index_sha256':old['index_sha256'],'v1_definitions_sha256':old['definitions_sha256'],'v2_index_sha256':f['index_sha256'],'v2_definitions_sha256':f['definitions_sha256'],'parent_delta_proof':str(B/'v1-v2-delta.json')}
(W/'v2-equality-proof.json').write_text(json.dumps(proof,indent=2)+'\n')
report=read(W/'cross-record-review-v1.json');live=read(W/'delta-v2-crosscheck.json');dry=read(W/'delta-v2-dry-run.json')
assert live['success'] and not live['data']['dry_run'] and not live['data']['skipped'];assert dry['success'] and dry['data']['dry_run'];assert {e['partner'] for e in live['data']['entries']}==set(changed)
updates={
'ADR-BDC-1105':'V2 now explicitly makes sc-bd-http the only transport forwarding uncached operations; sc-bd-cli answers db_unavailable for them. Cached callers avoid CLI latency while forwarded callers wait on bd. 1127 forbids local commit/outbox queuing only for writes actually forwarded under 1126; no CLI-forwarding obligation remains. Source a642561.',
'REQ-BDC-1105':'Whole normative object unchanged. V2 Dolt branch definition now consistently means a branch of the Dolt database, not a Git branch. Project/mount/protocol validation precedes 1126 forwarding; branch confinement still applies and 1127 does not bypass checks or require local persistence.',
'REQ-BDC-1111':'Whole normative object unchanged. V2 Dolt branch context now matches the canonical database-branch meaning. Ordinary pull stores scope query rows/closure; retention remains separate from handling a forwarded write. Owner 01MAGPF5YGYT7A39GFT4BC1G2Q explicitly makes 1127 pull explanation rationale only, not independent refresh or a third duty.',
'REQ-BDC-1120':'V2 file lifecycle is per database-and-branch mount and explicitly driven only by cached-operation requests. Forwarded requests neither open, reset the idle interval nor reopen SQLite. The former answered-from-file clause was removed; response origin stays with NFR1101 for cached requests and 1126 for forwarded requests. This resolves C1 without an inferred exception. Sources cfdad44/fb25b75.',
'REQ-BDC-1123':'V2 distinguishes a refused offline cached claim where bd still holds the row from 404 deletion, preserving pending-work/open-conflict retention. The admitted claim definition still excludes forwarded writes through canonical /v0 write. Applying or removing rows during cached claim reconciliation is not handling a forwarded write and does not violate 1127.',
'REQ-BDC-1126':'V2 forwarding applies only after mount/project/protocol validation and only with sc-bd-http plus reachable bd. Unreachable bd or sc-bd-cli receives 503; undefined operations get 404 after validation. 1127 owns only the no-local-commit/no-outbox effects of an actual forwarded write, leaving response policy to 1126. Source a642561. Cached-only 1120 lifecycle no longer forces an upstream answer from SQLite.'
}
for pr in report['pair_readings']:
 rid=pr['pair'][1]
 if rid in updates:
  pr.update({'definition_terms':[t for t,_ in y[rid]],'split_comparisons':sum(e['partner']==rid for e in live['data']['entries']),'resolution':updates[rid],'review_version':'v2','raw_evidence':str(W/'delta-v2-crosscheck.json'),'complete_imported_object_read':True,'attached_definitions_read':True})
 else:pr.update({'review_version':'v1-carried-forward-by-equality-proof','equality_proof':str(W/'v2-equality-proof.json')})
for finding in report['findings']:
 assert finding['id']=='C1';finding['status']='resolved';finding['resolution']='V2 REQ1120 S2-S4 and its cached operation definition explicitly limit opening/idle/reopening to cached operations and remove the answer-from-file duty. Its rationale excludes forwarded requests from lifecycle events. V2 REQ1126 forwards eligible uncached requests only over reachable sc-bd-http after validation. Hence no request requires both SQLite and bd answer origins. Source corrections cfdad44/fb25b75 and a642561.';finding['resolved_source']={'index':f['index'],'left_statements':[2,3,4],'right_statement':1,'definitions':f['definitions'],'source_commits':['cfdad44','fb25b75','a642561']}
report.update({'complete':True,'review_outcome':'complete; all 36 target pairs compatible and collateral finding C1 resolved','accepted':False,'index':f['index'],'index_sha256':f['index_sha256'],'definitions':f['definitions'],'definitions_sha256':f['definitions_sha256'],'definition_context_export':f['definition_export'],'unresolved_findings':[],'compared_records':36})
report['definition_context_reading'].update({'attached_term_bodies':sum(map(len,y.values())),'unique_term_body_pairs':len({tuple(d) for ds in y.values() for d in ds}),'method':'Initial whole-object/all-attached-context reading retained for 30 equal peers and unchanged target; reread whole objects and every attached definition for six changed peers. Verified both V1 and V2 frozen TTL attachment encodings exactly match their exports.'})
report['review_lineage']={'previous_manifest':str(W/'cross-record-review-v1.json'),'previous_manifest_sha256':sha(W/'cross-record-review-v1.json'),'parent_delta':str(B/'v1-v2-delta.json'),'equality_proof':str(W/'v2-equality-proof.json'),'changed_peers':changed,'unchanged_peer_count':30,'target_whole_object_and_context_unchanged':True,'updated_pair_readings':6,'v1_against_all':str(W/'crosscheck.json'),'v2_delta_dry_run':str(W/'delta-v2-dry-run.json'),'v2_delta_live':str(W/'delta-v2-crosscheck.json'),'v2_live_pairs':20,'v2_live_requests':3,'no_skipped':True,'method':'Carry forward only whole-object-plus-attached-context-equal V1 pairs; supersede every changed peer with V2 manual reading and actual split delta.'}
old_entries=read(W/'crosscheck.json')['data']['entries'];effective=[e for e in old_entries if e['partner'] not in changed]+live['data']['entries'];assert len(effective)==86;assert {e['partner'] for e in effective}==set(b)-{'REQ-BDC-1127'}
report['actual_crosscheck']={'lineage':'V1 all-36-peers actual plus V2 actual six-peer split delta; unchanged target and remaining peers verified equal','baseline':str(W/'crosscheck.json'),'delta':str(W/'delta-v2-crosscheck.json'),'delta_dry_run':str(W/'delta-v2-dry-run.json'),'success':True,'dry_run':False,'split':True,'compared_records':36,'effective_split_entries':len(effective),'delta_pairs':20,'delta_requests':3,'skipped':[],'model':live['data']['model'],'definitions_flag_used':False}
report['effective_pair_results']=effective
(W/'cross-record-review.json').write_text(json.dumps(report,indent=2)+'\n')
print('Updated V2 report: 36 peers / 86 effective comparisons; six changed peer readings; C1 resolved; no unresolved findings. Frozen hashes verified.')
