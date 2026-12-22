import json,subprocess
from pathlib import Path
f=json.loads(Path('.sc/judge-jev/review/final-freeze.json').read_text());j=str(Path('.codex/skills/judge-jev/scripts/jev_judge.py').resolve());summary=[]
for n in range(1114,1121):
 rid=f'REQ-BDC-{n}';w=Path('.sc/judge-jev/review/owner-design-final')/rid;w.mkdir(exist_ok=True)
 args=['uv','run','-q','--script',j,'crosscheck','--req',rid,'--against-all','--split','--index',f['index'],'--project','beads-cache']
 for phase,tail in [('dry',['--dry-run']),('actual',['--run-name',f'owner-design-final-{rid}'])]:
  p=w/('crosscheck-dry.json' if phase=='dry' else 'crosscheck.json')
  with p.open('w') as out,(w/f'crosscheck-{phase}.stderr').open('w') as err:r=subprocess.run(args+tail,stdout=out,stderr=err)
  d=json.loads(p.read_text());assert r.returncode==0 and d['success'],d
  if phase=='actual':
   x=d['data'];partners=sorted({e['partner'] for e in x['entries']});assert len(partners)==32 and not x.get('skipped');summary.append({'record':rid,'pairs':x['pairs'],'requests':x['requests'],'partners':partners,'skipped':x.get('skipped',[])})
  print(rid,phase,'ok',flush=True)
Path('.sc/judge-jev/review/owner-design-final/batch3-crosscheck-summary.json').write_text(json.dumps(summary,indent=2)+'\n')
