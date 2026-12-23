import json,hashlib
from pathlib import Path
P=Path('.sc/judge-jev/review/branch-scopes');W=P/'REQ-BDC-1111'; A='REQ-BDC-1111'
load=lambda p:json.loads(p.read_text());sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest();dump=lambda p,d:p.write_text(json.dumps(d,indent=2,ensure_ascii=False)+'\n')
f=load(P/'freeze.json'); old=load(P/'index.json');new=load(P/'index-v2.json');r1={r['id']:r for r in old['requirements']+old['decisions']};r2={r['id']:r for r in new['requirements']+new['decisions']}
c1=load(W/'review-v1/attached-contexts-read.json');c2=load(P/'definitions-by-record-v2.json')['by_record']; delta=load(P/'v1-v2-delta.json'); changed=set(delta['changed_objects_or_contexts'])
assert sha(P/'index-v2.json')==f['index_sha256']=='8c66a4f486fb17b242c5b68edddc0826a0e05f4c92a254003c83d35326922ede'
assert sha(P/'definitions-v2.ttl')==f['definitions_sha256']=='de0b288f18f833a5ffabdf98a78ac3239246f4898daf25187157a545005f2c6a'
proof=[]
for rid in sorted(set(r2)-changed):
 assert r1[rid]==r2[rid],rid
 assert sorted(c1[rid])==sorted(c2[rid]),rid
 proof.append({'record':rid,'whole_imported_object_identical':True,'attached_definition_term_text_pairs_identical':True})
assert len(proof)==31 and r1[A]==r2[A]
live=load(W/'crosscheck-v2-delta.json');dry=load(W/'dry-run-v2-delta.json');assert live['success'] and dry['success'];ld=live['data'];assert not ld['dry_run'] and ld['pairs']==16 and ld['requests']==2 and not ld['skipped'] and {e['partner'] for e in ld['entries']}==changed-{A}
m=load(W/'review-v1/cross-record-review.json');m.update(outcome='cross-review-complete',complete=True,scope_complete=True,accepted=False,index=str(P/'index-v2.json'),index_sha256=f['index_sha256'],definitions=str(P/'definitions-v2.ttl'),definitions_sha256=f['definitions_sha256'],blocking_question=None)
m['lineage']={'previous_review':str(W/'review-v1/cross-record-review.json'),'previous_index_sha256':sha(P/'index.json'),'previous_definitions_sha256':sha(P/'definitions.ttl'),'v1_v2_delta':str(P/'v1-v2-delta.json'),'unchanged_peer_proof':proof,'changed_records_or_contexts':sorted(changed),'candidate_object_unchanged':True,'candidate_definition_change':{'term':'Dolt branch','v1':dict(c1[A])['Dolt branch'],'v2':dict(c2[A])['Dolt branch']},'all_36_pair_interpretations_manually_reconsidered':True,'basis':'The canonical Dolt branch definition names a database branch, not a Git branch. The registered scope still selects exactly one database and Dolt branch, so retention remains branch-local. All 36 pair readings were reconsidered using this context.'}
notes={
'ADR-BDC-1105':'CLI versus HTTP transport determines how pulls acquire upstream rows; branch-local acquisition and retention work under either transport. Only HTTP forwards uncached operations; forwarding is not a pull.',
'REQ-BDC-1105':'Canonical Dolt branch meaning agrees with the branch selected by the registered scope. Each request remains confined to its database-and-branch mount; one daemon does not imply mixing retained rows between branches.',
'REQ-BDC-1120':'Each database-and-branch mount now has its own SQLite file. Closing an idle file handle preserves retained rows; cached requests reopen the same file. Forwarded requests do not drive this lifecycle. This agrees with branch-local scope acquisition and retention.',
'REQ-BDC-1123':'The owner fixed the absent-row case: S3 replaces only when bd still holds the issue; S4 removes on 404 not_found unless another pending outbox entry or open conflict pins it. S2 resolves the refused claim entry; any remaining pin is respected. S4 applies the general deletion rule of 1111(3) to this specific refusal, intentionally preserving the same exceptions rather than introducing a conflicting rule.',
'REQ-BDC-1126':'Mount, project and protocol validation precedes forwarding. HTTP forwards offered uncached requests; CLI or unreachable bd gives the unavailable response. Neither handling a forwarded response nor answering an undefined operation is a pull, so 1111 imposes no local acquisition on these paths.'}
for reading in m['pair_readings']:
 rid=reading['peer'];r=r2[rid];reading['imported_peer_clauses']=[s['text'] for s in r['requirement_statement']['statements']] if 'requirement_statement' in r else [r['decision']['text']]
 reading['candidate_canonical_branch_context_reconsidered']=True
 reading['v2_evidence']='whole changed object and attached definitions reread; actual split delta' if rid in changed else 'whole peer object and attached definitions identical to v1; all pair interpretations manually reread using v2 candidate context'
 if rid in notes:reading.update(reason=notes[rid],disposition='compatible or distinct ownership; no finding')
 assert reading['disposition']!='unresolved'
for finding in m['findings']:
 finding['status']='resolved';finding['resolution']={'authority':'Owner/architect source rulings c261a8a / fb25b75, incorporated into frozen v2 REQ-BDC-1123','change':'S3 is conditional on bd still holding the issue. New separate S4 handles 404 not_found with the pending-outbox/open-conflict exceptions from REQ-BDC-1111(3).','manual_counterexample_replay':'Resolve the refused claim entry. If another pending entry or open conflict remains, retain the row; otherwise remove it. No replacement with an absent bd row is required.','fresh_crosscheck':str(W/'crosscheck-v2-delta.json'),'new_peer_clauses':[s['text'] for s in r2['REQ-BDC-1123']['requirement_statement']['statements']]}
m['crosscheck_v1']=m.pop('crosscheck');m['crosscheck']={'coverage':'36 peers: 31 unchanged peers inherited with object/context identity proof, five changed peers live delta; candidate context manually reconsidered for every pair','v1_full':str(W/'review-v1/crosscheck.json'),'dry_delta':str(W/'dry-run-v2-delta.json'),'live_delta':str(W/'crosscheck-v2-delta.json'),'delta_pairs':16,'delta_requests':2,'delta_peers':sorted(changed-{A}),'model':ld['model'],'all_results_read':True,'skipped':[]}
m['attached_contexts_read']=str(W/'attached-contexts-read-v2.json');m['unique_attached_term_text_bodies_read']=len({tuple(pair) for pairs in c2.values() for pair in pairs});m['unresolved_findings']=0;m['source_coverage'].append({'v2_context_review':'All four storage duties unchanged; canonical Dolt branch definition reviewed. Sync remains owned by ordinary pull/outbox under source 1b6fffa; no additional 1111 sync obligation is inferred.'})
m['acceptance_note']='Cross-record review complete with the sole source finding resolved. Parent coordinates batch acceptance and candidate-context quality gates; this review does not claim phase acceptance.'
dump(W/'attached-contexts-read-v2.json',c2);dump(W/'cross-record-review.json',m)
print(json.dumps({'complete':m['complete'],'compared_records':len(m['compared_records']),'unresolved_findings':m['unresolved_findings'],'resolved_findings':len(m['findings']),'v2_delta_pairs':ld['pairs'],'unchanged_peer_proof':len(proof),'index_sha256':m['index_sha256'],'definitions_sha256':m['definitions_sha256']},indent=2))
