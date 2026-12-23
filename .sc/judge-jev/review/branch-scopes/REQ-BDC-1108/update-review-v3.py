import json,hashlib
from pathlib import Path
b=Path('.sc/judge-jev/review/branch-scopes');o=b/'REQ-BDC-1108';read=lambda p:json.loads(p.read_text());sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
f=read(b/'freeze.json');old=read(o/'cross-record-review-v2.json');x=json.loads(json.dumps(old));d=read(b/'v2-v3-delta.json');raw=read(o/'crosscheck-v3-delta.json')
for k in ['index','definitions']:assert sha(Path(f[k]))==f[k+'_sha256']
obj=lambda p:{r['id']:r for group in ['requirements','decisions'] for r in read(p)[group]}
a,c=obj(b/'index-v2.json'),obj(b/'index-v3.json');da=read(b/'definitions-by-record-v2.json')['by_record'];dc=read(b/'definitions-by-record-v3.json')['by_record'];proof=[]
for i in d['unchanged_objects_and_contexts']:
 assert a[i]==c[i] and da[i]==dc[i],i
 proof.append({'record_id':i,'object_equal':True,'attached_definition_terms_and_bodies_equal':True,'object_sha256':hashlib.sha256(json.dumps(c[i],sort_keys=True).encode()).hexdigest(),'context_sha256':hashlib.sha256(json.dumps(dc[i],sort_keys=True).encode()).hexdigest()})
assert len(proof)==35 and 'REQ-BDC-1108' in [p['record_id'] for p in proof]
assert raw['success'] and not raw['data']['dry_run'] and not raw['data']['skipped']
changed=d['changed_objects_or_contexts'];assert {e['partner'] for e in raw['data']['entries']}==set(changed)
leads=[e for e in raw['data']['entries'] if e['overlap_p']>=.9 or sum(e['relation'][k] for k in ['A restricts B','B restricts A','both'])>=.6];assert not leads
notes={
'REQ-BDC-1106':'All 28 implemented cached capability tokens are advertised. HTTP/reachable upstream contributes only forwarded-operation tokens; unsupported behaviours of cached operations remain excluded even when bd reports them. These advertisement rules do not require contacting bd while committing or answering admitted cached writes. Cached write operation membership used by 1108 remains unchanged.',
'REQ-BDC-1125':'bdc sends supported-argument command operations to the configured daemon or bd server URL and selected branch. Unsupported capability-dependent arguments are refused before the command operation request; a context handshake is explicitly permitted. Those refused client commands do not become admitted daemon cached writes. Sending a supported cached operation to the daemon does not require that daemon to contact upstream bd, so local commit/answer/atomic outbox remain compatible.'}
for p in x['pair_reading']:
 i=p['pair'][1]
 if i in changed:p.update({'resolution':notes[i],'snapshot':'v3','actual_split_entries':sum(e['partner']==i for e in raw['data']['entries']),'raw_delta':str(o/'crosscheck-v3-delta.json')})
 else:p.update({'snapshot':'v2-carried-forward-by-object-and-context-equality','equality_proof':True})
x.update({'snapshot':'v3','complete':True,'index':f['index'],'index_sha256':f['index_sha256'],'definitions':f['definitions'],'definitions_sha256':f['definitions_sha256'],'source_commit':f['source_commit'],'new_findings':[],'unresolved_findings':[]})
x['lineage']={'prior_manifest':str(o/'cross-record-review-v2.json'),'prior_manifest_sha256':sha(o/'cross-record-review-v2.json'),'prior_lineage':old['lineage'],'delta':str(b/'v2-v3-delta.json'),'delta_sha256':sha(b/'v2-v3-delta.json'),'retained_unchanged_peer_reviews':34,'updated_peer_reviews':2,'own_object_and_context_unchanged':True,'equality_checked_from_actual_imports_and_definition_exports':True,'equality_proof':proof}
x['manual_reading']['v3_delta']={'whole_changed_objects_read':changed,'all_attached_definitions_read':True,'definition_export':str(b/'definitions-by-record-v3.json'),'method':'Complete imported changed objects and attached terms read; unchanged peer reviews retained only after exact equality.'}
x['crosscheck']['coverage_method']='36 peers: 34 unchanged pairs inherited from V2 after exact equality, 2 changed peers updated by actual split V3 delta.'
x['crosscheck']['v3_delta']={'dry_run':str(o/'dry-run-v3-delta.json'),'actual':str(o/'crosscheck-v3-delta.json'),'against':changed,'split':True,'project':'beads-cache','definitions_argument_used':False,'success':True,'pairs':7,'requests':1,'skipped':[],'model':raw['data']['model'],'unique_partners':2,'new_leads':0}
x['source_coverage']['v3_compatibility_sources']={'capability_source':'3ee2a69','client_preflight_source':'454b920','cached_write_operation_membership_unchanged':True}
assert len(x['compared_records'])==x['compared_record_count']==36
assert all(p['status']=='resolved' for p in x['findings'])
(o/'cross-record-review.json').write_text(json.dumps(x,indent=2)+'\n');print(sha(o/'cross-record-review.json'))
