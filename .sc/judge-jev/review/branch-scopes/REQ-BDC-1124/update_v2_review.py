import json,pathlib,hashlib,shutil
base=pathlib.Path('.sc/judge-jev/review/branch-scopes'); own=base/'REQ-BDC-1124'; target=own/'cross-record-review.json'; old=own/'cross-record-review-v1.json'
if not old.exists(): shutil.copyfile(target,old)
v1=json.loads(old.read_text()); out=json.loads(old.read_text()); f=json.loads((base/'freeze.json').read_text()); delta=json.loads((base/'v1-v2-delta.json').read_text())
def records(path):
 data=json.loads(path.read_text()); return {r['id']:r for g in data.values() if isinstance(g,list) for r in g if isinstance(r,dict) and 'id' in r}
a,b=records(base/'index.json'),records(base/'index-v2.json'); da=json.loads((base/'definitions-by-record.json').read_text())['by_record']; db=json.loads((base/'definitions-by-record-v2.json').read_text())['by_record']
changed=sorted(k for k in a if a[k]!=b[k] or sorted(da[k])!=sorted(db[k])); assert changed==sorted(delta['changed_objects_or_contexts'])
assert 'REQ-BDC-1124' not in changed
assert len(a)==len(b)==37
for k in ('index','definitions'): assert hashlib.sha256(pathlib.Path(f[k]).read_bytes()).hexdigest()==f[k+'_sha256']
live=json.loads((own/'crosscheck-v2-delta.json').read_text()); dry=json.loads((own/'crosscheck-v2-delta-dry.json').read_text()); assert live['success'] and dry['success']; live=live['data']; assert not live['skipped']; assert sorted({e['partner'] for e in live['entries']})==changed
notes={
'ADR-BDC-1105': ('Transport choice and scope administration', 'CLI-first backend selection and HTTP-only uncached forwarding do not assign scope registration or removal to bd. Scope lifecycle remains daemon-local; no transport contradiction or duplicated decision.'),
'REQ-BDC-1105': ('Database and Dolt branch identity', 'Canonical Dolt branch context preserves the same branch meaning. A db@branch/custom scope fits the branch mount confinement; registering multiple named scopes does not add another daemon or change project-header checks.'),
'REQ-BDC-1111': ('Acquired-row retention and scope removal', 'Canonical registered-scope and Dolt-branch contexts retain their exact term/text. 1111 retains acquired beads while registered and pins pending/open-conflict work globally; 1124 removes registrations and drops unshared, unpinned beads after removal. Reported bd deletion is a separate removal trigger. The common pending-work guard is contextual overlap, not a deletable duplicate obligation.'),
'REQ-BDC-1120': ('Persistent file lifecycle and row lifecycle', 'The file now opens, idles and reopens only for cached operations. Closing a SQLite handle does not delete registrations or rows; a later cleanup can reopen the store as necessary without treating a forwarded request as a cached request. No incompatible duty with scope cleanup.'),
'REQ-BDC-1123': ('Refused offline claim and deferred cleanup', 'The still-present issue branch refreshes bd’s row; 404 removal uses the same pending/open-conflict retention guards. Resolving the claim can release later work while remaining pending entries retain the bead. Final cleanup after a removed scope has no retaining work is compatible with this transition; scope removal never mandates dropping a still-pinned bead.'),
'REQ-BDC-1126': ('Validated proxy requests and local scope CLI', 'Validation now precedes every proxy rule. Named-scope registration and CLI removal are local cache administration, with no requirement that they be undefined /v0 operations forwarded to bd. HTTP-only forwarding and CLI-transport unavailable responses do not prevent scope lifecycle duties.')}
for row in out['pair_readings']:
 peer=row['peer']
 if peer in notes:
  concern,note=notes[peer]; row.update(shared_concern=concern,disposition=note,finding='none',whole_record_and_attached_definitions_read=True,snapshot='frozen V2',validation='Whole V2 Raptor object and every attached term/text manually reread; live split delta crosscheck completed.')
 else: row['validation']='V1 full manual reading and live crosscheck carried forward by exact object and attached term/text equality.'
out.update(snapshot='frozen V2',complete=True,accepted=False,acceptance_eligible=True,index=f['index'],index_sha256=f['index_sha256'],definitions=f['definitions'],definitions_sha256=f['definitions_sha256'],findings=[],pending_final_delta_peers=[])
out['lineage']={'previous_manifest':str(old),'previous_index_sha256':v1['index_sha256'],'previous_definitions_sha256':v1['definitions_sha256'],'delta_proof':str(base/'v1-v2-delta.json'),'proof_recomputed':True,'candidate_object_and_attached_term_text_unchanged':True,'changed_peers_manually_reread':changed,'unchanged_peers_carried_forward':[p for p in out['compared_records'] if p not in changed],'unchanged_peer_count':30,'comparison_basis':'Exact whole imported Raptor object equality plus sorted attached term/text equality; authorized canonical IRI deduplication preserves candidate term/text.'}
out['raw_paths']['v2_delta_dry_run']=str(own/'crosscheck-v2-delta-dry.json'); out['raw_paths']['v2_delta_actual']=str(own/'crosscheck-v2-delta.json')
out['actual_comparisons_v1']=v1['actual_comparisons']; out['actual_comparisons']={'pairs':live['pairs'],'requests':live['requests'],'skipped':live['skipped'],'model':live['model'],'scope':'Six changed V2 peers; remaining thirty peers have exact V1 object/context equality'}
out['v2_model_leads']=[{'peer':'REQ-BDC-1111','statements':[3,4],'overlap_p':[0.3,0.62],'status':'resolved','resolution':'Shared retention guards apply to distinct triggers/scopes: global pending-work retention and bd-deletion cleanup versus registration removal and release. Deleting either record loses an independent obligation; no duplicate record or conflict.'}]
out['definition_observations']=[{'status':'resolved','resolution':'Owner-authorized canonical Dolt-branch and registered-scope IRI deduplication preserves candidate term/text; exact context equality confirmed.'}]
out['acceptance_note']='Complete V2 review: all 36 peers covered through 30 exact V1 equality carry-forwards and six whole-object/context manual rereadings with live split delta comparisons. No unresolved findings. Parent retains acceptance authority. No shared edits or quality reruns.'
assert len(out['pair_readings'])==len(out['compared_records'])==36
assert len(out['lineage']['unchanged_peers_carried_forward'])==30
assert out['source_coverage']==v1['source_coverage']
target.write_text(json.dumps(out,indent=2)+'\n'); print(json.dumps({'path':str(target),'changed_peers':changed,'unchanged_peers':30,'pairs':live['pairs'],'requests':live['requests'],'findings':out['findings'],'accepted':False},indent=2))
