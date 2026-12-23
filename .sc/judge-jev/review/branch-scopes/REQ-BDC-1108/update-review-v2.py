import json,hashlib
from pathlib import Path
b=Path('.sc/judge-jev/review/branch-scopes');o=b/'REQ-BDC-1108';sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest();read=lambda p:json.loads(p.read_text())
f=read(b/'freeze.json');v1=read(b/'index.json');v2=read(b/'index-v2.json');d=read(b/'v1-v2-delta.json');before=read(o/'cross-record-review-v1.json');review=json.loads(json.dumps(before));raw=read(o/'crosscheck-v2-delta.json')
for k in ['index','definitions']:assert sha(Path(f[k]))==f[k+'_sha256']
mapping=lambda x:{r['id']:r for r in x['requirements']+x['decisions']}
x,y=mapping(v1),mapping(v2);dc1=read(b/'definitions-by-record.json')['by_record'];dc2=read(b/'definitions-by-record-v2.json')['by_record'];changed=d['changed_objects_or_contexts'];unchanged=d['unchanged_objects_and_contexts'];assert len(changed)==6 and len(unchanged)==31
proof=[]
for i in unchanged:
 assert x[i]==y[i] and dc1[i]==dc2[i],i
 proof.append({'record_id':i,'object_equal':True,'attached_definition_terms_and_bodies_equal':True,'object_sha256':hashlib.sha256(json.dumps(y[i],sort_keys=True).encode()).hexdigest(),'context_sha256':hashlib.sha256(json.dumps(dc2[i],sort_keys=True).encode()).hexdigest()})
assert raw['success'] and not raw['data']['dry_run'] and not raw['data']['skipped'];assert {e['partner'] for e in raw['data']['entries']}==set(changed)
leads=[]
for e in raw['data']['entries']:
 score=sum(e['relation'][k] for k in ['A restricts B','B restricts A','both'])
 if score>=.6 or e['overlap_p']>=.9:leads.append(e)
assert not leads
notes={
'ADR-BDC-1105':'CLI transport remains MVP and HTTP is the only forwarding transport. Cached operations do not wait for CLI invocation; pusher bears that cost. Under CLI uncached operations return db_unavailable. This preserves 1108 cached write local commit/answer/outbox behavior; HTTP-only forwarding is disjoint.',
'REQ-BDC-1105':'Whole object unchanged; attached contexts re-read. Each request is confined to its database/branch mount and project validation precedes admission. 1108 admitted writes exclude local 400/404/409 refusals. Branch-local transactions coexist with one daemon.',
'REQ-BDC-1111':'Whole object unchanged; attached contexts re-read. Pull retention and pending/conflict protection apply after local acceptance. Deletion reporting retention rule is compatible with durable outbox insertion and updated 1123 deletion handling.',
'REQ-BDC-1120':'Per-mount files now open/close/reopen only for cached operations; forwarded requests do not drive lifecycle. A cached write may reopen its branch-specific SQLite file and commit/answer locally. Prior collateral answer-from-file conflict with 1126 is resolved by explicit cached scope and removal of a general answer obligation.',
'REQ-BDC-1123':'Admitted offline claim remains a successful local cached write and obtains an outbox entry. Later refusal resolves that entry; existing upstream rows replace local rows, while upstream 404 removes the row subject to pending/open-conflict retention. A later upstream 404 is not an initial local admission refusal; initial commit and response remain valid.',
'REQ-BDC-1126':'Forwarding response rules now start only after mount/project/protocol validation. HTTP plus reachable bd forwards uncached requests; CLI or unreachable bd returns 503; undefined operations receive 404. These requests exclude cached operations, so 1108 local acceptance/atomic outbox rules remain disjoint. Initial validation refusals retain their own response.'}
for pair in review['pair_reading']:
 peer=pair['pair'][1]
 if peer in changed:
  pair.update({'resolution':notes[peer],'snapshot':'v2','actual_split_entries':sum(e['partner']==peer for e in raw['data']['entries']),'raw_delta':str(o/'crosscheck-v2-delta.json')})
 else:pair.update({'snapshot':'v1-carried-forward-by-object-and-context-equality','equality_proof':True})
review.update({'snapshot':'v2','complete':True,'compared_records':36,'index':f['index'],'index_sha256':f['index_sha256'],'definitions':f['definitions'],'definitions_sha256':f['definitions_sha256'],'source_commit':f['source_commit'],'new_findings':[],'unresolved_findings':[]})
review['lineage']={'prior_manifest':str(o/'cross-record-review-v1.json'),'prior_manifest_sha256':sha(o/'cross-record-review-v1.json'),'delta':str(b/'v1-v2-delta.json'),'delta_sha256':sha(b/'v1-v2-delta.json'),'retained_unchanged_peer_reviews':30,'updated_peer_reviews':6,'own_object_and_context_unchanged':True,'equality_checked_from_actual_imports_and_definition_exports':True,'equality_proof':proof}
review['manual_reading']['v2_delta']={'whole_changed_objects_read':changed,'all_attached_definitions_read':True,'definition_export':str(b/'definitions-by-record-v2.json'),'method':'Complete imported changed objects and attached term bodies read; 30 peer readings carried only after exact object/context equality.'}
review['crosscheck']['v1_basis']=dict(before['crosscheck']);review['crosscheck']['coverage_method']='36 peers: 30 unchanged pairs inherited after exact equality, 6 changed peers updated by actual split delta.'
review['crosscheck']['v2_delta']={'dry_run':str(o/'dry-run-v2-delta.json'),'actual':str(o/'crosscheck-v2-delta.json'),'against':changed,'split':True,'project':'beads-cache','definitions_argument_used':False,'success':True,'pairs':20,'requests':3,'skipped':[],'model':raw['data']['model'],'unique_partners':6,'new_leads':0}
for c in review['collateral_observations']:
 if c['pair']==['REQ-BDC-1120.s4','REQ-BDC-1126.s1/s2']:
  c['status']='resolved-in-v2';c['resolution']='cfdad44/fb25b75: 1120 now explicitly limits lifecycle events to cached operations and omits the universal answer-from-file duty. Its rationale explicitly excludes forwarded requests; 1126 forwarding remains uncached. Re-read current whole objects and attached definitions.'
review['findings'].append({'kind':'collateral-scope-conflict','pair':['REQ-BDC-1120','REQ-BDC-1126'],'source':'V1 manual review observation; v2 whole imported objects and contexts; source cfdad44/fb25b75 plus a642561 HTTP-only forwarding/CLI503.','status':'resolved-in-v2','resolution':'Lifecycle now explicitly cached-only. No request must simultaneously be answered from SQLite and upstream. 1126 applies after validation and only HTTP forwards; CLI returns unavailable.'})
(o/'cross-record-review.json').write_text(json.dumps(review,indent=2)+'\n');print('manifest',sha(o/'cross-record-review.json'));print('complete',review['complete'],'peers',review['compared_records'],'new leads',len(leads),'equality proof records',len(proof))
