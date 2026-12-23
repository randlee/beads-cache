# /// script
# dependencies = ["rdflib"]
# ///
import hashlib,json
from pathlib import Path
from collections import Counter
from rdflib import Graph,Namespace
b=Path('.sc/judge-jev/review/branch-scopes');w=b/'NFR-BDC-1101';rid='NFR-BDC-1101'
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
canon=lambda o:hashlib.sha256(json.dumps(o,sort_keys=True,separators=(',',':')).encode()).hexdigest()
ip=b/'index-v2.json';dp=b/'definitions-v2.ttl'
assert sha(ip)=='8c66a4f486fb17b242c5b68edddc0826a0e05f4c92a254003c83d35326922ede'
assert sha(dp)=='de0b288f18f833a5ffabdf98a78ac3239246f4898daf25187157a545005f2c6a'
x=json.loads(ip.read_text());records={r['id']:r for r in x['requirements']+x['decisions']}
g=Graph().parse(dp);JJ=Namespace('urn:judge-jev:ontology#');REPO=Namespace('urn:raptor:repo:beads-cache#');contexts={}
for k in records:
 nodes=set()
 for a in g.subjects(JJ.record,REPO[k]):nodes.update(g.objects(a,JJ.definition));nodes.update(g.subjects(JJ.attachedTo,a))
 contexts[k]=sorted([{'term':str(g.value(d,JJ['term'])),'text':str(g.value(d,JJ.text)),'source':str(g.value(d,JJ.source))} for d in nodes],key=lambda r:(r['term'],r['text'],r['source']))
v1=json.loads((w/'v1-object-context-proof.json').read_text())
changed=sorted(k for k in records if records[k]!=v1['objects'][k] or contexts[k]!=v1['contexts'][k])
expected=['ADR-BDC-1105','REQ-BDC-1105','REQ-BDC-1111','REQ-BDC-1120','REQ-BDC-1123','REQ-BDC-1126']
assert changed==expected
same=sorted(set(records)-set(changed));assert len(same)==31 and rid in same
proof={'candidate_unchanged':True,'unchanged_peers':sorted(set(same)-{rid}),'unchanged_peer_count':30,'changed_peers':changed,'index_v1_sha256':v1['index_sha256'],'definitions_v1_sha256':v1['definitions_sha256'],'index_v2_sha256':sha(ip),'definitions_v2_sha256':sha(dp),'comparison':'Whole imported objects plus every sorted attached term/text/source body compared by equality.','objects_and_contexts':{k:{'object_equal':records[k]==v1['objects'][k],'contexts_equal':contexts[k]==v1['contexts'][k],'v2_object_sha256':canon(records[k]),'v2_context_sha256':canon(contexts[k])} for k in records}}
(w/'v2-equality-proof.json').write_text(json.dumps(proof,indent=2)+'\n')
manifest=w/'cross-record-review.json';v1_manifest=w/'cross-record-review-v1.json'
assert not v1_manifest.exists()
v1_manifest.write_bytes(manifest.read_bytes());r=json.loads(manifest.read_text())
delta=json.loads((w/'delta-v2-crosscheck.json').read_text());dry=json.loads((w/'delta-v2-dry-run.json').read_text());assert delta['success'] and dry['success']
d=delta['data'];assert d['skipped']==[] and sorted({e['partner'] for e in d['entries']})==expected
reasons={
'ADR-BDC-1105':'CLI is the MVP upstream transport; only configured HTTP forwards uncached requests. The full decision explicitly distinguishes cached callers that do not wait from forwarded callers that wait for bd. Transport latency does not impose a wait on NFR1101 cached answers.',
'REQ-BDC-1105':'Branch mount and project checks constrain destination and validation using local information. The refreshed branch-mount definition preserves default-branch aliases and requires no upstream wait for a cached answer.',
'REQ-BDC-1111':'Branch-scoped pull and local retention provide the rows used by cached answers. Pull itself may contact bd; neither the registered-scope definition nor retention duties require cached requests to wait for that pull.',
'REQ-BDC-1120':'Only cached requests open, refresh idle time, or reopen the mount SQLite file. Local file opening and reopening can precede a local answer without waiting on bd. Forwarded requests do not trigger this lifecycle or fall within NFR1101.',
'REQ-BDC-1123':'An admitted offline claim succeeds locally. Later delivery refusal resolves the entry and restores or conditionally removes the row; 404 cleanup retains rows protected by pending work or open conflicts. These later effects do not delay the initial cached claim response.',
'REQ-BDC-1126':'Mount/project/protocol validation precedes the forwarding rules. Offered uncached operations are explicitly disjoint from the cached read/write sets; HTTP forwarding, CLI/unreachable 503 and undefined-operation 404 duties impose no upstream wait on cached answers.'}
counts=Counter(e['partner'] for e in d['entries'])
for p in r['pair_readings']:
 k=p['record']
 if k in changed:
  ob=records[k];p.update(finding='none',assessment='compatible',reason=reasons[k],peer_clauses=[s['text'] for s in ob['requirement_statement']['statements']] if 'requirement_statement' in ob else [ob['decision']['text']],all_sections_read=list(ob),whole_record_sha256=canon(ob),attached_definitions_read=contexts[k],compared_split_pairs=counts[k],review_snapshot='V2',raw_comparison_path=str(w/'delta-v2-crosscheck.json'))
 else:p.update(review_snapshot='V1 retained by proven whole-object/context equality to V2')
r.update(index=str(ip),index_sha256=sha(ip),definitions=str(dp),definitions_sha256=sha(dp),complete=True,snapshot_review_complete=True,final_corpus_review_complete=True,accepted=False,acceptance_eligible=True,pending_final_delta=[],whole_candidate_read=records[rid],candidate_attached_definitions_read=contexts[rid],actual_split_pairs=sum(p['compared_split_pairs'] for p in r['pair_readings']),actual_requests=r['actual_requests']+d['requests'],findings=[],no_findings=True)
r['raw_paths'].update(delta_dry_run=str(w/'delta-v2-dry-run.json'),delta_live=str(w/'delta-v2-crosscheck.json'))
r['lineage']={'v1_manifest':str(v1_manifest),'v1_object_context_proof':str(w/'v1-object-context-proof.json'),'v1_v2_delta':str(b/'v1-v2-delta.json'),'independent_equality_proof':str(w/'v2-equality-proof.json'),'retained_unchanged_peers':30,'candidate_unchanged':True,'updated_peers':changed,'delta_split_pairs':d['pairs'],'delta_requests':d['requests'],'v1_full_split_pairs':85,'v1_full_requests':11,'total_live_requests':14,'note':'Current effective pair coverage reuses unchanged V1 pair results and substitutes six V2 peer comparisons.'}
r['delta_model_leads_reviewed']=[{**e,'restriction_sum':round(sum(e['relation'].get(k,0) for k in ['A restricts B','B restricts A','both']),3),'classification':'lead only; no finding','disposition':reasons[e['partner']]} for e in d['entries'] if e['overlap_p']>=.3 or sum(e['relation'].get(k,0) for k in ['A restricts B','B restricts A','both'])>=.4]
r['review_method']='Read all 37 whole imported V1 objects and attached term bodies. Independently proved A and 30 peers unchanged as complete objects and contexts in V2. Read all six changed whole V2 objects and attached definitions; ran dry and actual split delta against all six and inspected all 20 results. All 36 peer pairs covered in final V2. Probabilities are leads only. No concrete findings remain. No quality, record, shared-definition, commit or bead changes performed. Parent owns final acceptance.'
assert len(r['pair_readings'])==36 and len(r['compared_records'])==36
manifest.write_text(json.dumps(r,indent=2)+'\n')
print(json.dumps({'manifest':str(manifest),'sha256':sha(manifest),'effective_pairs':r['actual_split_pairs'],'delta_pairs':d['pairs'],'unchanged_peers':30,'findings':r['findings'],'accepted':False},indent=2))
