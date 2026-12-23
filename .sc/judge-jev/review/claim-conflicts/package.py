"""Package the lost-claim quality and final cross-record review evidence once."""
import json,hashlib
from pathlib import Path
ROOT=Path(__file__).resolve().parents[4];P=ROOT/'.sc/judge-jev';W=P/'review/claim-conflicts'
def read(p):return json.loads(Path(p).read_text())
def write(p,x):Path(p).write_text(json.dumps(x,indent=2)+'\n')
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
f=read(W/'freeze.json');assert sha(ROOT/f['index'])==f['index_sha256'] and sha(ROOT/f['definitions'])==f['definitions_sha256']
old={r['record_id']:r for r in read(W/'previous-quality-summary.json')['records']}
selected={r['record_id']:r for r in read(W/'selected-rewrites.json')}
context=set(f['context_refresh']);review_ids=set(selected)|context
idx=read(ROOT/f['index']);ids={r['id'] for r in idx['requirements']+idx['decisions']}
assert len(ids)==38 and len(selected)==3 and len(context)==9
reviews={}
for rid in sorted(review_ids):
 p=W/rid/'cross-record-review.json';r=read(p)
 assert r['complete'] is True and set(r['compared_records'])==ids-{rid},rid
 assert r['index_sha256']==f['index_sha256'] and r['definitions_sha256']==f['definitions_sha256'],rid
 assert all(a['status']=='resolved' for a in r.get('findings',[])),rid
 reviews[rid]=str(p.relative_to(ROOT))
cg=read(W/'context-gate.json');gates={r['id']:r for r in cg['data']['records']};assert set(gates)==context
assert all(r['pass'] and r['comparable'] and not r['borderline'] for r in gates.values())
# Context runs use preserved V1; prove all nine unchanged objects/term bodies equal finalV2.
v1=read(W/'index.json');objects=lambda x:{r['id']:r for r in x['requirements']+x['decisions']}
a=objects(v1);b=objects(idx);c=read(W/'definitions-by-record.json')['by_record'];d=read(ROOT/f['definition_export'])['by_record']
assert all(a[r]==b[r] and c[r]==d[r] for r in context)
raws=[read(W/f'context-r{i}.json') for i in [1,2,3]]
assert all(x['success'] and x['data']['dry_run'] is False for x in raws)
for rid in context:
 rs=[next(r for r in x['data']['results'] if r['record']['id']==rid) for x in raws]
 sig=lambda r:(r['record'],r['tree']['sha256'],r['definitions'])
 assert sig(rs[0])==sig(rs[1])==sig(rs[2]),rid
coverage={'complete':True,'changed_candidates':sorted(selected),'context_changed_unchanged_records':sorted(context),
 'reviewed_peers_each':37,'reviews':reviews,'index_sha256':f['index_sha256'],'definitions_sha256':f['definitions_sha256'],
 'carry_forward':'26 unchanged objects and attached term/text contexts retain frozen gates and unchanged-pair reviews. Three fresh candidates and nine changed-context records each have full37-peer review; initial whole-corpus comparisons plus final actual changed-peer deltas cover all changed pairs.'}
write(W/'cross-record-review.json',coverage)
rows=[];events=[]
for rid in sorted(ids):
 if rid in selected:
  row=dict(selected[rid]);row.pop('private_context',None)
  parent=Path(row['raw_author_manifest']).parent
  row.update(input=str(parent/'input.json'),result=row['raw_author_manifest'],selected_quality_index=row['index'],
   final_context_basis='Three actual identical private runs; final supplied term/text context identical.')
 elif rid in context:
  row=dict(old[rid]);gate=gates[rid]
  row['superseded_quality']={'gate':row['gate'],'raw_results':row['raw_results'],'reason':'Owner expands shared conflict definition to refused existing-issue claims.'}
  row.update(index=str((W/'index.json').relative_to(ROOT)),selected_quality_index=str((W/'index.json').relative_to(ROOT)),
   gate=str((W/'context-gate.json').relative_to(ROOT)),raw_results=[str((W/f'context-r{i}.json').relative_to(ROOT)) for i in [1,2,3]],
   definitions=[str((W/'definitions.ttl').relative_to(ROOT))],verdicts=gate['verdicts'],lowest_gating_median=gate['lowest']['median'],borderline=gate['borderline'],
   final_context_basis='Three actual identical V1 context checks; finalV2 object and term/text body exactly equal. Owner ruling01MAH1V235WCZV9F51J16GJG9E.')
 else:row=dict(old[rid]);row['carry_forward_verified']=True
 row.update(accepted=True,status='accepted candidate',acceptance='accepted candidate',phase_accepted=False,review_complete=True,cross_record_review_complete=True,
   final_index=f['index'],cross_record_review_delta=str((W/'cross-record-review.json').relative_to(ROOT)))
 if rid in review_ids:row.update(cross_record_review=reviews[rid],compared_peer_count=37)
 assert sha(ROOT/row['file'])==row['sha256'],rid
 assert len(row['raw_results'])==3 and row['verdicts'].count('yes')>=2 and not row['borderline'],rid
 rows.append(row)
 if rid in review_ids:events.append({'id':rid,'sha256':row['sha256'],'runs':row['raw_results'],'lowest':row['lowest_gating_median'],
  'gate':row['gate'],'cross_record_review':reviews[rid],'index_sha256':f['index_sha256'],'definitions_sha256':f['definitions_sha256'],'phase_accepted':False,'batch':'claim-conflicts'})
summary={'freeze':'.sc/judge-jev/review/final-freeze.json','record_count':38,'quality_passed':38,'accepted_candidates':38,'held':[],
 'phase_accepted':False,'records':rows,'review_coverage':coverage,
 'selection_rule':'Two owner-authorized fresh rewrites plus one new record; nine exact shared-definition consumer refreshes;26unchanged gates carried. First1112candidatepassed butcrossreviewfound owner-confirmed outbox-retention gap; fresh source addedfourthduty. All actual runs preserved; no score selection or gate changes.'}
assert not (W/'packaged.json').exists(),'Packaging appends events; run once only'
write(W/'quality-summary.json',summary);write(P/'review/final-quality-summary.json',summary);write(P/'review/final-freeze.json',f)
with (P/'accepted.jsonl').open('a') as out:
 for e in events:out.write(json.dumps(e)+'\n')
latest={e['id']:e for e in map(json.loads,(P/'accepted.jsonl').read_text().splitlines())}
assert all(latest[r['record_id']]['sha256']==r['sha256'] for r in rows)
t=['| Record | Three verdicts | Lowest gating median | Review |','| --- | --- | ---: | --- |']
for r in rows:t.append(f"| {r['record_id']} | {' / '.join(r['verdicts'])} | {r['lowest_gating_median']:.2f} | {'37 current peers' if r['record_id'] in review_ids else 'Frozen + changed-pair coverage'} |")
(P/'review/final-quality-table.md').write_text('\n'.join(t)+'\n')
write(W/'packaged.json',{'record_count':38,'events_appended':len(events),'phase_accepted':False})
print('Packaged38candidateacceptances,12current37-peerreviews;phaseacceptancefalse')
