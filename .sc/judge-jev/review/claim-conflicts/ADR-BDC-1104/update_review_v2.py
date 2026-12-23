import json,hashlib
from pathlib import Path
w=Path('.sc/judge-jev/review/claim-conflicts/ADR-BDC-1104');base=w.parent
read=lambda p:json.loads(Path(p).read_text())
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
old=read(w/'cross-record-review-v1.json');f=read(base/'freeze.json');proof=read(w/'equality-proof-v2.json');delta=read(w/'delta-v2-crosscheck.json');idx=read(base/'index-v2.json')
rs={r['id']:r for r in idx['requirements']+idx['decisions']}
assert sha(base/'index-v2.json')==f['index_sha256']==proof['index_sha256']
assert sha(base/'definitions-v2.ttl')==f['definitions_sha256']==proof['definitions_sha256']
assert proof['changed_objects_or_contexts']==['REQ-BDC-1112']
assert delta['success'] and delta['data']['dry_run'] is False and delta['data']['pairs']==4
assert set(e['partner'] for e in delta['data']['entries'])=={'REQ-BDC-1112'}
assert set(old['compared_records'])==set(rs)-{'ADR-BDC-1104'}
r=dict(old)
r.update({'complete':True,'index':f['index'],'index_sha256':f['index_sha256'],'definitions':f['definitions'],'definitions_sha256':f['definitions_sha256'],'review_mode':'incremental full-scope review, with independently verified object/context equality and a fresh live delta against the only changed peer','version':'v2','source_commit':f['source_commit'],'delta_crosscheck':str(w/'delta-v2-crosscheck.json'),'delta_dry_run':str(w/'delta-v2-dry-run.json'),'equality_proof':str(w/'equality-proof-v2.json'),'raw_paths':old['raw_paths']+[str(w/'delta-v2-dry-run.json'),str(w/'delta-v2-crosscheck.json')],'pairs':94,'requests':13,'previous_full_scope_pairs':93,'previous_full_scope_requests':12,'delta_pairs':4,'delta_requests':1,'retained_unchanged_split_pairs':90,'actual_live_comparisons_issued_across_both_versions':97,'skipped':[]})
r['lineage']={'previous_manifest':str(w/'cross-record-review-v1.json'),'previous_manifest_sha256':sha(w/'cross-record-review-v1.json'),'previous_index_sha256':old['index_sha256'],'previous_definitions_sha256':old['definitions_sha256'],'delta_index':f['index'],'delta_index_sha256':f['index_sha256'],'delta_definitions_sha256':f['definitions_sha256'],'independent_equality_proof':str(w/'equality-proof-v2.json'),'equality_proof_sha256':sha(w/'equality-proof-v2.json'),'unchanged_candidate':'ADR-BDC-1104','unchanged_other_peers':36,'changed_peer':'REQ-BDC-1112','retained_review_basis':'Candidate plus the remaining 36 peer objects and their resolved attached definition IRI/term/text/source/location lists are identical. V1 manual pair readings and raw comparisons for those peers remain valid. The changed whole peer and all its definitions were read in v2 and all four of its statements were freshly compared.'}
r['pair_readings']=[dict(x) for x in old['pair_readings']]
for item in r['pair_readings']:
 if item['peer']=='REQ-BDC-1112':
  item['governing_imported_clauses']=[s['text'] for s in rs['REQ-BDC-1112']['requirement_statement']['statements']]
  item['assessment']='The first three clauses operationalize the ADR version model and resolution choice for revised conflicts, including refused queued claims and absent base for creates. The new fourth clause retains the refused outbox entry in state conflict until resolution under REQ-BDC-1122. This preserves the identity/state needed to resolve the stored conflict and complements, rather than replaces, keeping its versions. The ADR requires no early outbox deletion or silent resolution, so there is no incompatible behavior or unclear duplicated ownership.'
  item['review_version']='v2 whole-object and attached-definition review; four fresh live split comparisons'
 else:item['review_version']='v1 reading retained after independent v2 object/context equality proof'
r['source_coverage']=old['source_coverage']+[{'source':'Owner-authorized REQ-BDC-1112 brief at b226a919, obligation 4; ANC-014; plan §3.3','clause':'Retain each conflicted write’s refused outbox entry in state conflict until explicit resolution under REQ-BDC-1122','covered_by':'REQ-BDC-1112.s4 now makes retention explicit; ADR-BDC-1104 continues preserving both versions until resolution and imposes no contrary outbox lifecycle. REQ-BDC-1122 supplies the resolved transition.'}]
r['model_leads']=[e for e in old['model_leads'] if e['entry']['partner']!='REQ-BDC-1112']
for e in delta['data']['entries']:
 restriction=sum(e['relation'].get(k,0) for k in ['A restricts B','B restricts A','both'])
 if restriction>=.4 or e['overlap_p']>=.7:r['model_leads'].append({'entry':e,'restriction_sum':restriction,'finding':'none','assessment':'Compatible ADR policy refined by REQ-BDC-1112, with explicit operational ownership; no unresolved duplicate.'})
assert not r['findings'];assert len(r['compared_records'])==len(r['pair_readings'])==37
(w/'cross-record-review.json').write_text(json.dumps(r,indent=2)+'\n')
print('V2 complete: 37 peers, 94 current split pairs (90 retained + 4 fresh), no findings. Original V1 evidence preserved.')
