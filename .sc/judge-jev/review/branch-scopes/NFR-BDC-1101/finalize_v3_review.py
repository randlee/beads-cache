# /// script
# dependencies = ["rdflib"]
# ///
import hashlib,json
from pathlib import Path
from rdflib import Graph,Namespace
b=Path('.sc/judge-jev/review/branch-scopes');w=b/'NFR-BDC-1101';rid='NFR-BDC-1101'
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
canon=lambda o:hashlib.sha256(json.dumps(o,sort_keys=True,separators=(',',':')).encode()).hexdigest()
JJ=Namespace('urn:judge-jev:ontology#');REPO=Namespace('urn:raptor:repo:beads-cache#')
def load(v):
 x=json.loads((b/f'index-{v}.json').read_text());records={r['id']:r for r in x['requirements']+x['decisions']};g=Graph().parse(b/f'definitions-{v}.ttl');contexts={}
 for k in records:
  nodes=set()
  for a in g.subjects(JJ.record,REPO[k]):nodes.update(g.objects(a,JJ.definition));nodes.update(g.subjects(JJ.attachedTo,a))
  contexts[k]=sorted([{'term':str(g.value(d,JJ['term'])),'text':str(g.value(d,JJ.text)),'source':str(g.value(d,JJ.source))} for d in nodes],key=lambda r:(r['term'],r['text'],r['source']))
 return records,contexts
ip=b/'index-v3.json';dp=b/'definitions-v3.ttl'
assert sha(ip)=='d4d303699cb076dbd400e9d376e963f55cfbc70bbae01e22c41726b9da32d8a8'
assert sha(dp)=='88f87ffb08ca86f9f8f2523010059e5ddf706add7d80cc30a1696d1234ed4659'
old,oc=load('v2');records,contexts=load('v3')
changed=sorted(k for k in records if records[k]!=old[k] or contexts[k]!=oc[k]);assert changed==['REQ-BDC-1106','REQ-BDC-1125']
same=sorted(set(records)-set(changed));assert len(same)==35 and rid in same
proof={'candidate_unchanged':True,'unchanged_peers':sorted(set(same)-{rid}),'unchanged_peer_count':34,'changed_peers':changed,'index_v2_sha256':sha(b/'index-v2.json'),'definitions_v2_sha256':sha(b/'definitions-v2.ttl'),'index_v3_sha256':sha(ip),'definitions_v3_sha256':sha(dp),'comparison':'Whole imported objects plus every sorted attached term/text/source body independently compared by equality.','objects_and_contexts':{k:{'object_equal':records[k]==old[k],'contexts_equal':contexts[k]==oc[k],'v3_object_sha256':canon(records[k]),'v3_context_sha256':canon(contexts[k])} for k in records}}
(w/'v3-equality-proof.json').write_text(json.dumps(proof,indent=2)+'\n')
p=w/'cross-record-review.json';backup=w/'cross-record-review-v2.json';assert not backup.exists();backup.write_bytes(p.read_bytes());r=json.loads(p.read_text())
delta=json.loads((w/'delta-v3-crosscheck.json').read_text());dry=json.loads((w/'delta-v3-dry-run.json').read_text());assert delta['success'] and dry['success'];d=delta['data'];assert not d['skipped'] and d['pairs']==7 and {e['partner'] for e in d['entries']}==set(changed)
reasons={
'REQ-BDC-1106':'The three duties specify context response contents: 28 implemented cached capability tokens, HTTP-online forwarded-operation tokens reported by bd, and exclusion of unsupported cached behaviours. Context remains a cached read with no token of its own. The record prescribes no synchronous upstream fetch per context request or freshness interval; already reported upstream token data can contribute to local context answers. It adds no requirement to wait for bd before answering, so both records can hold.',
'REQ-BDC-1125':'This record governs the bdc client sending HTTP to its configured target, which may be the daemon or a bd serve host. NFR1101 governs how the daemon answers cached operations without waiting for upstream bd. Client-to-target HTTP is not daemon-to-upstream waiting. Capability discovery may precede refusal of an unsupported argument, while its operation request is forbidden; the daemon can answer that context request locally. JSON parity and branch selection add no upstream wait to the cached answer path.'}
for q in r['pair_readings']:
 k=q['record']
 if k in changed:
  ob=records[k];q.update(finding='none',assessment='compatible',reason=reasons[k],peer_clauses=[s['text'] for s in ob['requirement_statement']['statements']],all_sections_read=list(ob),whole_record_sha256=canon(ob),attached_definitions_read=contexts[k],compared_split_pairs=sum(e['partner']==k for e in d['entries']),review_snapshot='V3',raw_comparison_path=str(w/'delta-v3-crosscheck.json'))
 else:q['v3_retention']='Whole object and attached term/text/source context independently equal to V2.'
r.update(index=str(ip),index_sha256=sha(ip),definitions=str(dp),definitions_sha256=sha(dp),complete=True,snapshot_review_complete=True,final_corpus_review_complete=True,accepted=False,acceptance_eligible=True,pending_final_delta=[],whole_candidate_read=records[rid],candidate_attached_definitions_read=contexts[rid],actual_split_pairs=sum(q['compared_split_pairs'] for q in r['pair_readings']),actual_requests=r['actual_requests']+d['requests'],findings=[],no_findings=True)
r['raw_paths'].update(delta_v3_dry_run=str(w/'delta-v3-dry-run.json'),delta_v3_live=str(w/'delta-v3-crosscheck.json'))
r['lineage_v3']={'v2_manifest':str(backup),'v2_v3_delta':str(b/'v2-v3-delta.json'),'independent_equality_proof':str(w/'v3-equality-proof.json'),'retained_unchanged_peers':34,'candidate_unchanged':True,'updated_peers':changed,'delta_split_pairs':7,'delta_requests':1,'total_live_requests':15,'source_commits':['3ee2a69','454b920']}
r['delta_v3_model_leads_reviewed']=[{**e,'restriction_sum':round(sum(e['relation'].get(k,0) for k in ['A restricts B','B restricts A','both']),3),'classification':'lead only; no finding','disposition':reasons[e['partner']]} for e in d['entries'] if sum(e['relation'].get(k,0) for k in ['A restricts B','B restricts A','both'])>=.4]
r['source_coverage_v3']={'cached_read_clause_unchanged':True,'cached_write_clause_unchanged':True,'cached_operation_term_bodies_unchanged':True,'context_has_no_capability_token':True,'explanation':'V3 changes advertisements and client refusal discovery. Neither changes the cached operation set or the local nonwaiting response duties.'}
r['review_method']='All 37 V1 whole objects/attached terms reviewed; V2 six-peer delta reviewed. Independently verified A and 34 peers as whole objects and attached term/text/source contexts unchanged from V2 to V3. Read both changed V3 objects in full and all attached definition bodies; dry and actual split delta covers seven clauses, no skips. Manually classified the HTTP component-boundary probability lead. All 36 final V3 peer pairs covered; no findings remain. No quality, record, shared-definition, commit or bead changes. Parent owns acceptance.'
assert len(r['compared_records'])==36 and len(r['pair_readings'])==36
p.write_text(json.dumps(r,indent=2)+'\n')
print(json.dumps({'manifest':str(p),'sha256':sha(p),'effective_pairs':r['actual_split_pairs'],'delta_pairs':7,'unchanged_peers':34,'findings':[],'accepted':False},indent=2))
