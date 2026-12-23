import json,hashlib
from pathlib import Path
P=Path('.sc/judge-jev/review/branch-scopes');W=P/'REQ-BDC-1111';A='REQ-BDC-1111'
load=lambda p:json.loads(p.read_text());sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest();dump=lambda p,d:p.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n')
assert sha(P/'index-v3.json')=='d4d303699cb076dbd400e9d376e963f55cfbc70bbae01e22c41726b9da32d8a8'
assert sha(P/'definitions-v3.ttl')=='88f87ffb08ca86f9f8f2523010059e5ddf706add7d80cc30a1696d1234ed4659'
i2=load(P/'index-v2.json');i3=load(P/'index-v3.json');r2={r['id']:r for r in i2['requirements']+i2['decisions']};r3={r['id']:r for r in i3['requirements']+i3['decisions']};c2=load(P/'definitions-by-record-v2.json')['by_record'];c3=load(P/'definitions-by-record-v3.json')['by_record']; changed={'REQ-BDC-1106','REQ-BDC-1125'}
proof=[]
for rid in sorted(set(r3)-changed):
 assert r2[rid]==r3[rid] and sorted(c2[rid])==sorted(c3[rid]),rid
 proof.append({'record':rid,'whole_imported_object_identical':True,'attached_definition_term_text_pairs_identical':True})
assert len(proof)==35
live=load(W/'crosscheck-v3-delta.json');dry=load(W/'dry-run-v3-delta.json');assert live['success'] and dry['success'];ld=live['data'];assert not ld['dry_run'] and ld['pairs']==7 and ld['requests']==1 and not ld['skipped'] and {e['partner'] for e in ld['entries']}==changed
m=load(W/'cross-record-review-v2.json');m.update(index=str(P/'index-v3.json'),index_sha256=sha(P/'index-v3.json'),definitions=str(P/'definitions-v3.ttl'),definitions_sha256=sha(P/'definitions-v3.ttl'))
m['lineage_v1_v2']=m.pop('lineage');m['lineage']={'previous_review':str(W/'cross-record-review-v2.json'),'previous_index_sha256':sha(P/'index-v2.json'),'previous_definitions_sha256':sha(P/'definitions-v2.ttl'),'v2_v3_delta':str(P/'v2-v3-delta.json'),'unchanged_object_and_context_proof':proof,'unchanged_peer_count':34,'candidate_object_and_context_unchanged':True,'changed_peers':sorted(changed),'source_authority':'Architect briefs 3ee2a69 / 454b920','scope':'All 36 peers: 34 peer reviews inherited with exact object/context equality; two changed peers fully reread and live delta checked.'}
notes={'REQ-BDC-1106':'Capabilities identify offered operations and behaviours, not retained membership. The 28-token cached baseline, HTTP-only forwarded union and exclusion of unsupported cached behaviours neither broaden registered scope queries nor evict retained beads. Branch-local acquisition, query-omission retention, reported deletion and pending/conflict pins remain compatible.','REQ-BDC-1125':'The client checks the target context and may refuse unsupported arguments before the operation request, while allowing capability preflight. This constrains client invocation, not which acquired beads remain stored. Supported requests use the selected Dolt branch consistently with the registered scope branch; no client cache logic or new pull/refresh obligation is introduced.'}
for reading in m['pair_readings']:
 rid=reading['peer']
 if rid in changed:
  reading.update(reason=notes[rid],disposition='compatible or distinct ownership; no finding',imported_peer_clauses=[s['text'] for s in r3[rid]['requirement_statement']['statements']],v3_evidence='whole changed imported object and all attached definitions manually read; all live delta entries read')
 else:reading['v3_evidence']='whole imported peer object and attached definitions identical to v2; candidate object and context also identical'
m['crosscheck_v2']=m.pop('crosscheck');m['crosscheck']={'coverage':'36 peers through inherited v2 review plus exact object/context equality and live delta','dry_delta':str(W/'dry-run-v3-delta.json'),'live_delta':str(W/'crosscheck-v3-delta.json'),'delta_pairs':7,'delta_requests':1,'delta_peers':sorted(changed),'model':ld['model'],'all_results_read':True,'skipped':[]}
m['attached_contexts_read']=str(W/'attached-contexts-read-v3.json');m['unique_attached_term_text_bodies_read']=len({tuple(p) for ps in c3.values() for p in ps});m['source_coverage'].append({'v3_context_review':'Candidate four storage duties and attached definitions are identical to v2. Two changed peers govern capability advertisement and client argument gating; neither changes acquisition/retention/deletion/pin ownership.'})
assert m['complete'] and m['scope_complete'] and len(m['compared_records'])==36 and all(x['status']=='resolved' for x in m['findings'])
dump(W/'attached-contexts-read-v3.json',c3);dump(W/'cross-record-review.json',m)
print(json.dumps({'complete':m['complete'],'peers':len(m['compared_records']),'delta_pairs':ld['pairs'],'delta_requests':ld['requests'],'unchanged_peer_count':34,'unresolved_findings':m['unresolved_findings'],'index_sha256':m['index_sha256'],'definitions_sha256':m['definitions_sha256']},indent=2))
