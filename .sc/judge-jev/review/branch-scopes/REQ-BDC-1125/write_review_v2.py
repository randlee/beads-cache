# /// script
# dependencies = ["rdflib"]
# ///
import hashlib,json
from pathlib import Path
from rdflib import Graph,Namespace
p=Path('.sc/judge-jev/review/branch-scopes'); w=p/'REQ-BDC-1125'; rid='REQ-BDC-1125'
sha=lambda q:hashlib.sha256(Path(q).read_bytes()).hexdigest()
index=p/'index-v2.json';defs=p/'definitions-v2.ttl'
assert sha(index)=='8c66a4f486fb17b242c5b68edddc0826a0e05f4c92a254003c83d35326922ede'
assert sha(defs)=='de0b288f18f833a5ffabdf98a78ac3239246f4898daf25187157a545005f2c6a'
v1=json.loads((w/'cross-record-review-v1.json').read_text()); x1=json.loads((p/'index.json').read_text());x2=json.loads(index.read_text())
r1={r['id']:r for r in x1['requirements']+x1['decisions']};r2={r['id']:r for r in x2['requirements']+x2['decisions']}
assert len(r1)==len(r2)==37 and set(r1)==set(r2)
j=Namespace('urn:judge-jev:ontology#');repo=Namespace(x2['metadata']['repository']+'#');g1=Graph().parse(p/'definitions.ttl');g2=Graph().parse(defs)
def context(g,rid):
 nodes=set()
 for a in g.subjects(j.record,repo[rid]):
  nodes.update(g.objects(a,j.definition));nodes.update(g.subjects(j.attachedTo,a))
 return sorted((str(g.value(d,j['term'])),str(g.value(d,j.text)),str(g.value(d,j.source))) for d in nodes)
def tc(g,rid):return sorted((a,b) for a,b,c in context(g,rid))
delta=json.loads((p/'v1-v2-delta.json').read_text());changed=delta['changed_objects_or_contexts'];unchanged=delta['unchanged_objects_and_contexts']
assert len(changed)==6 and len(unchanged)==31
assert all(r1[i]==r2[i] and tc(g1,i)==tc(g2,i) for i in unchanged)
assert r1[rid]==r2[rid] and tc(g1,rid)==tc(g2,rid)
actualchanged=sorted(i for i in r1 if r1[i]!=r2[i] or tc(g1,i)!=tc(g2,i));assert actualchanged==sorted(changed)
raw=json.loads((w/'crosscheck-v2-delta.json').read_text());assert raw['success'];d=raw['data'];assert not d['dry_run'] and not d['skipped'];assert set(e['partner'] for e in d['entries'])==set(changed);assert d['pairs']==20
updates={
'ADR-BDC-1105':('compatible','The revised ADR explicitly confines MVP CLI and remote HTTP forwarding to the daemon-to-bd backend. Candidate still sends bd-compatible frontend HTTP to its configured daemon or bd host. The forwarding unavailability under sc-bd-cli changes server availability, not the command interface, HTTP message format or same-state JSON comparison; no bd-serve supervision is required.'),
'REQ-BDC-1105':('compatible','Whole object is unchanged; its Dolt branch definition now reuses the authorized canonical provider. Candidate selects a branch from repository configuration, and the daemon confines each request to its mount branch. Project/header checks and one daemon port remain compatible with the client destination and branch-selection contract.'),
'REQ-BDC-1111':('compatible','Whole object is unchanged; canonical Dolt branch and registered-scope provider reuse changes attached terminology. Storage retains acquired rows and pending work under its own rules. Candidate JSON equality is conditional on the same state, so it does not demand deleting retained rows or matching different upstream/cache states.'),
'REQ-BDC-1120':('compatible','The file lifecycle now applies only to cached-operation requests; forwarded client requests neither open the SQLite file nor reset its idle interval. Candidate owns frontend command messages and output, and imposes no competing server file or response-source policy. The previously pending cached-only boundary is now present in statements, rationale, criteria and attached definition.'),
'REQ-BDC-1123':('compatible','An admitted claim may succeed through the daemon while upstream bd is unreachable. Candidate same-state output equality does not force direct disconnected bd-host availability. The revised peer handles both an existing upstream row and 404 absence with pending-work/open-conflict retention; this downstream reconciliation does not alter frontend wire compatibility.'),
'REQ-BDC-1126':('compatible','Mount, project and protocol validation now explicitly precedes all forwarding/unavailable/undefined-operation responses. Candidate sends the pinned frontend HTTP messages; peer selects bd response, 503 or 404 only after validation and according to server transport/reachability. Candidate promises command/interface compatibility, not offline success for all upstream-defined commands.')}
rows=[]
for old in v1['pair_readings']:
 i=old['partner']; row=dict(old)
 if i in updates:
  entries=[e for e in d['entries'] if e['partner']==i]
  row.update(classification=updates[i][0],reading=updates[i][1],peer_object_sha256=hashlib.sha256(json.dumps(r2[i],sort_keys=True,separators=(',',':')).encode()).hexdigest(),peer_normative_evidence=[s['text'] for s in r2[i]['requirement_statement']['statements']] if 'requirement_statement' in r2[i] else [r2[i]['decision']['text']],definition_context=context(g2,i),model_entry_count=len(entries),highest_overlap_p=max(e['overlap_p'] for e in entries),review_snapshot='V2',whole_object_read=True,attached_definitions_read=True,raw_comparison=str(w/'crosscheck-v2-delta.json'))
 else:
  row.update(review_snapshot='V1 retained by V2 object and term/text equality proof',raw_comparison=str(w/'crosscheck.json'))
 rows.append(row)
assert len(rows)==36 and len({r['partner'] for r in rows})==36
out=dict(v1);out.update(snapshot='V2',complete=True,accepted=False,acceptance_eligible=False,index=str(index),index_sha256=sha(index),definitions=str(defs),definitions_sha256=sha(defs),pair_readings=rows,pending_final_delta=[],findings=[],candidate_object_and_quality_context_unchanged=True)
out['raw_paths']={'v1_dry_run':str(w/'dry-run.json'),'v1_live':str(w/'crosscheck.json'),'v2_delta_dry_run':str(w/'dry-run-v2-delta.json'),'v2_delta_live':str(w/'crosscheck-v2-delta.json')}
out['comparison']={'v1_full_scope':v1['comparison'],'v2_changed_peer_delta':{'pairs':d['pairs'],'requests':d['requests'],'model':d['model'],'skipped':[]},'current_peer_coverage':36}
out['lineage']={'preserved_v1_manifest':str(w/'cross-record-review-v1.json'),'v1_manifest_sha256':sha(w/'cross-record-review-v1.json'),'v1_index_sha256':v1['index_sha256'],'v1_definitions_sha256':v1['definitions_sha256'],'delta_proof':str(p/'v1-v2-delta.json'),'delta_proof_sha256':sha(p/'v1-v2-delta.json'),'changed_peers_reread_and_live_compared':changed,'unchanged_peers_retained':[i for i in unchanged if i!=rid],'candidate_unchanged':True,'equality_proof':{'verified_locally':True,'object_and_judge_term_text_equal_records':unchanged,'object_and_judge_term_text_equal_peer_count':30,'definitions_compared_as':'Sorted attached (term,text) values for each whole Raptor record; provider IRI/source metadata are not Jev definition text.'}}
out['definition_observations_reported_to_parent']=[{'term':o['term'],'status':'resolved','source':'Owner-authorized canonical definition reuse 01MAGQN0D2ZTVGCXPR3RVXS3JT','resolution':'V2 definitions use canonical provider attachments; the changed REQ-BDC-1105 and REQ-BDC-1111 contexts were reread and live-compared. Candidate own term/text context is unchanged.'} for o in v1['definition_observations_reported_to_parent']]
out['review_note']='V2 cross-record review complete: 30 unchanged peers retained by locally verified whole-object and attached term/text equality, six changed peers fully reread with definitions and 20 actual split delta comparisons. No candidate normative findings or unresolved review findings. Source coverage remains complete. This review makes no final acceptance claim; parent owns integration and acceptance. No shared record/definition edits or quality reruns.'
(w/'cross-record-review.json').write_text(json.dumps(out,ensure_ascii=False,indent=2)+'\n')
print(json.dumps({'snapshot':out['snapshot'],'complete':out['complete'],'accepted':out['accepted'],'peers':len(rows),'delta_pairs':d['pairs'],'delta_requests':d['requests'],'findings':out['findings'],'pending_final_delta':out['pending_final_delta'],'unchanged_peer_proof':30}))
