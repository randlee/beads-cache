import json, subprocess
from pathlib import Path
j=str(Path('.codex/skills/judge-jev/scripts/jev_judge.py').resolve()); idx='.sc/judge-jev/review/final-index-32-v1.json'
delta=['NFR-BDC-1102','REQ-BDC-1109','REQ-BDC-1112','REQ-BDC-1121','REQ-BDC-1122']; summary=[]
for n in range(1114,1121):
 rid=f'REQ-BDC-{n}'; w=Path('.sc/judge-jev/author')/rid
 base=['uv','run','-q','--script',j,'crosscheck','--req',rid,'--split','--index',idx,'--project','beads-cache']
 for partner in delta:base+=['--against',partner]
 for suffix,extra in [('dry',['--dry-run']),('actual',['--run-name',f'phase-e-full-final32-delta-{rid}'])]:
  out=w/('crosscheck-final-delta-dry.json' if suffix=='dry' else 'crosscheck-final-delta.json')
  with out.open('w') as f, (w/f'crosscheck-final-delta-{suffix}.stderr').open('w') as e:r=subprocess.run(base+extra,stdout=f,stderr=e)
  data=json.loads(out.read_text()); assert r.returncode==0 and data['success'],data
  print(json.dumps({'record':rid,'phase':suffix,'success':True}),flush=True)
  if suffix=='actual':
   d=data['data']; assert not d.get('skipped'); assert {x['partner'] for x in d['entries']}==set(delta)
   summary.append({'record':rid,'success':True,'pairs':d['pairs'],'requests':d['requests'],'partners':delta,'skipped':d.get('skipped',[])})
Path('.sc/judge-jev/batches/batch-3/final-delta-crosscheck-summary.json').write_text(json.dumps(summary,indent=2)+'\n')
