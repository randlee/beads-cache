"""Package selected actual quality evidence and completed final corpus reviews once."""
import hashlib,json
from pathlib import Path
ROOT=Path(__file__).resolve().parents[4]
P=ROOT/'.sc/judge-jev';W=P/'review/branch-scopes'
def read(p):return json.loads(Path(p).read_text())
def write(p,x):Path(p).write_text(json.dumps(x,indent=2)+'\n')
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
f=read(W/'freeze.json')
assert sha(ROOT/f['index'])==f['index_sha256']
assert sha(ROOT/f['definitions'])==f['definitions_sha256']
old={r['record_id']:r for r in read(W/'previous-quality-summary.json')['records']}
selected={r['record_id']:r for r in read(W/'selected-rewrites.json')}
x=read(ROOT/f['index']);ids={r['id'] for r in x['requirements']+x['decisions']}
assert len(ids)==37 and len(selected)==15
review_ids=set(selected)|{'REQ-BDC-1121'};reviews={}
for rid in sorted(review_ids):
 p=W/rid/'cross-record-review.json';r=read(p)
 assert r['complete'] and set(r['compared_records'])==ids-{rid},rid
 assert r['index_sha256']==f['index_sha256'] and r['definitions_sha256']==f['definitions_sha256'],rid
 assert all(a['status']=='resolved' for a in r.get('findings',[])),rid
 reviews[rid]=str(p.relative_to(ROOT))
delta={'complete':True,'changed_candidates':sorted(selected),'context_changed_unchanged_records':['REQ-BDC-1121'],
 'reviewed_peers_each':36,'reviews':reviews,'index_sha256':f['index_sha256'],'definitions_sha256':f['definitions_sha256'],
 'carry_forward':'21 unchanged record objects and term/text contexts retain frozen quality and pair evidence. Fifteen fresh candidates and one changed-context record have full corpus coverage; preserved whole-corpus comparisons plus final live peer deltas cover every changed pair.'}
write(W/'cross-record-review.json',delta)
context=next(r for r in read(W/'context-gate.json')['data']['records'] if r['id']=='REQ-BDC-1121')
assert context['pass'] and context['comparable'] and not context['borderline']
rows=[];events=[]
for rid in sorted(ids):
 if rid in selected:
  row=dict(selected[rid]);row.pop('private_context',None)
  row.update(input=str(Path(row['gate']).parent/'input.json'),result=str(Path(row['gate']).parent/'quality-ready.json'),
    selected_quality_index=row['index'],final_context_basis='Three actual identical private runs; supplied term/text context identical to final graph.')
 elif rid=='REQ-BDC-1121':
  row=dict(old[rid]);row.update(gate=str((W/'context-gate.json').relative_to(ROOT)),
    raw_results=[str((W/f'context-r{i}.json').relative_to(ROOT)) for i in range(1,4)],
    verdicts=context['verdicts'],lowest_gating_median=context['lowest']['median'],borderline=context['borderline'],
    definitions=[f['definitions']],selected_quality_index=str((W/'index.json').relative_to(ROOT)),
    final_context_basis='Owner-authorized /v0 write definition change; three actual V1 runs. Unchanged object and final term/text context verified identical to V1.')
 else:
  row=dict(old[rid]);row['carry_forward_verified']=True
 row.update(accepted=True,acceptance='accepted candidate',phase_accepted=False,review_complete=True,
   cross_record_review_complete=True,final_index=f['index'],cross_record_review_delta=str((W/'cross-record-review.json').relative_to(ROOT)))
 if rid in review_ids:row.update(cross_record_review=reviews[rid],compared_peer_count=36)
 if rid in {'REQ-BDC-1105','REQ-BDC-1111'}:
  cg=next(r for r in read(W/'canonical-context-gate.json')['data']['records'] if r['id']==rid)
  assert cg['pass'] and cg['comparable'] and not cg['borderline']
  row['superseded_private_quality']={'gate':row['gate'],'raw_results':row['raw_results'],'reason':'Owner canonical shared Dolt branch definition replaces local variant.'}
  row.update(gate=str((W/'canonical-context-gate.json').relative_to(ROOT)),
    raw_results=[str((W/f'canonical-context-r{i}.json').relative_to(ROOT)) for i in range(1,4)],
    verdicts=cg['verdicts'],lowest_gating_median=cg['lowest']['median'],borderline=cg['borderline'],
    definitions=[f['definitions']],selected_quality_index=str((W/'index-v2.json').relative_to(ROOT)),
    final_context_basis='Three actual identical V2 runs with owner-authorized canonical Dolt branch definition; V3 object and term/text context verified equal to V2 in v2-v3-delta.json.')
 assert sha(ROOT/row['file'])==row['sha256'],rid
 assert row['verdicts'].count('yes')>=2 and not row['borderline'],rid
 rows.append(row)
 if rid in review_ids:
  events.append({'id':rid,'sha256':row['sha256'],'runs':row['raw_results'],'lowest':row['lowest_gating_median'],
   'gate':row['gate'],'cross_record_review':reviews[rid],'index_sha256':f['index_sha256'],
   'definitions_sha256':f['definitions_sha256'],'phase_accepted':False,'batch':'branch-scopes'})
summary={'freeze':'.sc/judge-jev/review/final-freeze.json','record_count':37,'quality_passed':37,
 'accepted_candidates':37,'held':[],'phase_accepted':False,'records':rows,'review_coverage':delta,
 'selection_rule':'Fifteen owner-authorized from-scratch records plus one context-only refresh. All three actual runs retained; no confidence selection. Twenty-one unchanged objects/contexts retain frozen gates. Superseded failed drafts/source-intake blockers preserved with architect rulings.'}
assert not (W/'packaged.json').exists(),'Packaging appends events; run once only'
write(W/'quality-summary.json',summary);write(P/'review/final-quality-summary.json',summary)
write(P/'review/final-freeze.json',f)
with (P/'accepted.jsonl').open('a') as out:
 for e in events:out.write(json.dumps(e)+'\n')
latest={e['id']:e for e in map(json.loads,(P/'accepted.jsonl').read_text().splitlines())}
assert all(latest[r['record_id']]['sha256']==r['sha256'] for r in rows)
t=['| Record | Three verdicts | Lowest gating median | Review |','| --- | --- | ---: | --- |']
for r in rows:t.append(f"| {r['record_id']} | {' / '.join(r['verdicts'])} | {r['lowest_gating_median']:.2f} | {'36 current peers' if r['record_id'] in review_ids else 'Frozen + changed pair coverage'} |")
(P/'review/final-quality-table.md').write_text('\n'.join(t)+'\n')
write(W/'packaged.json',{'record_count':37,'events_appended':len(events),'phase_accepted':False})
print('Packaged37 candidate acceptances,16 current reviews; phase acceptance false')
