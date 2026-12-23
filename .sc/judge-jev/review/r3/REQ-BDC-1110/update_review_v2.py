import hashlib,json
from pathlib import Path
from rdflib import Graph,Namespace
W=Path('.sc/judge-jev/review/r3');O=W/'REQ-BDC-1110';J=Namespace('urn:judge-jev:ontology#');R=Namespace('urn:raptor:repo:beads-cache#')
read=lambda p:json.loads(Path(p).read_text()); sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
v1=read(W/'index.json');v2=read(W/'index-v2.json');old={r['id']:r for r in v1['requirements']+v1['decisions']};new={r['id']:r for r in v2['requirements']+v2['decisions']};changed=['ADR-BDC-1104','REQ-BDC-1113'];assert sorted(k for k in old if old[k]!=new[k])==changed
assert old['REQ-BDC-1110']==new['REQ-BDC-1110'];peers=sorted(set(new)-{'REQ-BDC-1110'});unchanged=sorted(set(peers)-set(changed));assert len(unchanged)==30

def contexts(file):
 g=Graph().parse(file);out={}
 for rid in new:
  ds=set()
  for a in g.subjects(J.record,R[rid]): ds.update(g.objects(a,J.definition));ds.update(g.subjects(J.attachedTo,a))
  out[rid]=sorted((str(d),str(g.value(d,J['term'])),str(g.value(d,J.text)),str(g.value(d,J.source)))for d in ds)
 return out
c1=contexts(W/'definitions.ttl');c2=contexts(W/'definitions-v2.ttl')
assert all(c1[rid]==c2[rid]for rid in unchanged+['REQ-BDC-1110'])
review=read(O/'cross-record-review-v1.json');freeze=read(W/'freeze.json');raw=read(O/'crosscheck-delta.json');assert raw['success'];assert raw['data']['pairs']==4;assert raw['data']['requests']==1;assert not raw['data']['skipped'];assert sorted({e['partner']for e in raw['data']['entries']})==changed
assert sha(W/'index-v2.json')==freeze['index_sha256'];assert sha(W/'definitions-v2.ttl')==freeze['definitions_sha256']
notes={'ADR-BDC-1104':'REQ1110 classifies a create refused because bd holds its ID as a conflict. ADR1104 now explicitly represents that conflict without a prior base, preserving ours and theirs and forbidding a fabricated base. This refines representation after the candidate classification without conflicting with the accepted-create ID immutability rule. No ambiguous ownership duplication: candidate classifies identity collision; ADR chooses the storage model.', 'REQ-BDC-1113':'A create-ID collision recorded under REQ1110 triggers the configured job under REQ1113 with base=null, consistent with no common prior row. No configured job means no invocation; a failing job does not stop delivery. The hook owns notification and payload, while the candidate owns local identity and collision classification. No conflict, overlap of unclear ownership, or source gap.'}
for pair in review['pairreading']:
 rid=pair['partner']
 if rid in changed:
  r=new[rid];pair['evidence']=[s['text']for s in r['requirement_statement']['statements']]if rid.startswith('REQ-')else[r['decision']['text']];pair['definitions_reviewed']=[[v[1],v[2]]for v in c2[rid]];pair['reason']=notes[rid];pair['live_comparisons']=[{'statement_index':e['statement_index'],'overlap_p':e['overlap_p'],'relation':e['relation']}for e in raw['data']['entries']if e['partner']==rid];pair['delta_reviewed']=True;pair['all_imported_sections_read']=True
review.update({'index':str(W/'index-v2.json'),'index_sha256':sha(W/'index-v2.json'),'definitions':str(W/'definitions-v2.ttl'),'definitions_sha256':sha(W/'definitions-v2.ttl'),'complete':True,'outcome':'pass','compared_records':peers,'compared_record_count':32,'findings':[],'delta_review':{'old_manifest':str(O/'cross-record-review-v1.json'),'old_manifest_sha256':sha(O/'cross-record-review-v1.json'),'full_scope_actual_results':str(O/'crosscheck.json'),'full_scope_pairs':70,'full_scope_peer_count':32,'delta_dryrun':str(O/'crosscheck-delta-dry.json'),'delta_actual_results':str(O/'crosscheck-delta.json'),'delta_actual_sha256':sha(O/'crosscheck-delta.json'),'delta_pairs':4,'delta_requests':1,'delta_peer_ids':changed,'candidate_object_and_definition_context_unchanged':True,'unchanged_peer_objects_and_contexts_count':30,'unchanged_peer_ids':unchanged,'unchanged_comparison':'Compared complete imported objects and attached definition IRIs, terms, texts and sources between v1 and v2.'}})
review['evidence']['index_version']='v2';review['evidence']['definitions_read']=str(W/'definitions-v2.ttl');review['evidence']['candidate']=new['REQ-BDC-1110'];review['evidence']['full_scope_result']=str(O/'crosscheck.json');review['evidence']['delta_result']=str(O/'crosscheck-delta.json');review['evidence']['actual_statement_pairs_over_review_history']=74
(O/'cross-record-review.json').write_text(json.dumps(review,indent=2)+'\n')
print(json.dumps({k:review[k]for k in ['record_id','complete','outcome','index_sha256','definitions_sha256','compared_record_count','findings']},indent=2))
