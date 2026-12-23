import json,hashlib
from pathlib import Path
P=Path('.sc/judge-jev/review/claim-conflicts');W=P/'REQ-BDC-1111';A='REQ-BDC-1111'
load=lambda p:json.loads(p.read_text());sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest();dump=lambda p,d:p.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n')
assert sha(P/'index-v2.json')=='bbcb513e176b05cbd59b02b986396787e12d0ff68201aae52a262f9f2cbddac8'
assert sha(P/'definitions-v2.ttl')=='4ae94a4bbb313572d889c5ffe2c9de5a2cc0445c4db56a9bdf0c1a6dcd87ad64'
i1=load(P/'index.json');i2=load(P/'index-v2.json');r1={r['id']:r for r in i1['requirements']+i1['decisions']};r2={r['id']:r for r in i2['requirements']+i2['decisions']};c1=load(P/'definitions-by-record.json')['by_record'];c2=load(P/'definitions-by-record-v2.json')['by_record'];proof=[]
for rid in sorted(set(r2)-{'REQ-BDC-1112'}):
 assert r1[rid]==r2[rid] and sorted(c1[rid])==sorted(c2[rid]),rid
 proof.append({'record':rid,'whole_imported_object_identical':True,'attached_definition_term_text_pairs_identical':True})
assert len(proof)==37
live=load(W/'crosscheck-v2-delta.json');dry=load(W/'dry-run-v2-delta.json');ld=live['data'];assert live['success'] and dry['success'] and not ld['dry_run'] and ld['pairs']==4 and ld['requests']==1 and not ld['skipped'] and {e['partner'] for e in ld['entries']}=={'REQ-BDC-1112'}
m=load(W/'cross-record-review-v1.json');m.update(index=str(P/'index-v2.json'),index_sha256=sha(P/'index-v2.json'),definitions=str(P/'definitions-v2.ttl'),definitions_sha256=sha(P/'definitions-v2.ttl'))
m['lineage']={'previous_review':str(W/'cross-record-review-v1.json'),'previous_index_sha256':sha(P/'index.json'),'previous_definitions_sha256':sha(P/'definitions.ttl'),'v1_v2_delta':str(P/'v1-v2-delta.json'),'source_authority':'owner b226a919','unchanged_object_and_context_proof':proof,'candidate_object_and_context_unchanged':True,'unchanged_peer_count':36,'changed_peers':['REQ-BDC-1112']}
m['crosscheck_v1']=m.pop('crosscheck');m['crosscheck']={'coverage':'37 peers: 36 inherited peers with exact object/context equality and unchanged candidate context; changed1112 fully reread plus actual split delta','dry':str(W/'dry-run-v2-delta.json'),'raw':str(W/'crosscheck-v2-delta.json'),'dry_sha256':sha(W/'dry-run-v2-delta.json'),'raw_sha256':sha(W/'crosscheck-v2-delta.json'),'actual_live':True,'split':True,'project':'beads-cache','delta_peers':['REQ-BDC-1112'],'delta_pairs':4,'delta_requests':1,'model':ld['model'],'skipped':[],'all_results_read':True}
for reading in m['pair_readings']:
 if reading['peer']=='REQ-BDC-1112':
  reading.update(reason='The common conflict term still includes refused queued claims for existing issues.1111 retains the bead while the conflict is open;1112 preserves its versions and now also retains the refused outbox entry in state conflict until1122 resolution. These concern distinct stored objects. A conflict-state entry need not be pending to pin its bead: the open-conflict exception is independent. On resolution1122 sets the entry resolved; remaining pending entries independently retain the bead. No retention or deletion condition conflicts.',imported_peer_clauses=[s['text'] for s in r2['REQ-BDC-1112']['requirement_statement']['statements']],attached_definitions=c2['REQ-BDC-1112'],raw_entry_count=4,v2_evidence='Whole changed imported object and all12 attached definitions manually read; all four actual delta entries read.')
 else:reading['v2_evidence']='Whole imported object and attached definitions identical to v1, as are candidate object and context.'
for lead in m['model_leads']:
 if lead['pair']==[A,'REQ-BDC-1112.s2']:lead['overlap_p']=0.65;lead['rechecked_v2']=True
m['source_coverage'].append({'concern':'Conflicted outbox entry versus retained bead','source':'Owner b226a919; frozen1112(4),1111(3)/(4),1122(1)','reading':'1112 now explicitly preserves the refused outbox entry in conflict state until resolution.1111 separately preserves the bead via the open-conflict pin, even though the entry is not pending. Neither duty duplicates or weakens the other; resolution releases this pin and changes the entry to resolved, with other pending/open pins still honored.'})
m['attached_contexts_read']=str(W/'attached-contexts-read-v2.json');m['unique_attached_term_text_bodies_read']=len({tuple(x) for ps in c2.values() for x in ps});m['source_commit']=load(P/'freeze.json')['source_commit'];assert m['complete'] and len(m['compared_records'])==37 and not m['findings'] and m['unresolved_findings']==0
dump(W/'attached-contexts-read-v2.json',c2);dump(W/'cross-record-review.json',m)
print(json.dumps({'complete':m['complete'],'scope_peers':len(m['compared_records']),'unchanged_peer_count':36,'delta_pairs':4,'unresolved_findings':0,'index_sha256':m['index_sha256'],'definitions_sha256':m['definitions_sha256']},indent=2))
