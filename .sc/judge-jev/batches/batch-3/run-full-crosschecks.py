import json, subprocess
from pathlib import Path
root=Path.cwd(); j=root/'.codex/skills/judge-jev/scripts/jev_judge.py'; idx='.sc/judge-jev/review/full-index.json'
summary=[]
for n in range(1114,1121):
 rid=f'REQ-BDC-{n}'; w=Path('.sc/judge-jev/author')/rid
 base=['uv','run','-q','--script',str(j),'crosscheck','--req',rid,'--against-all','--split','--index',idx,'--project','beads-cache']
 for suffix,extra in [('dry',['--dry-run']),('full',['--run-name',f'phase-e-full-{rid}'])]:
  out=w/('crosscheck-full-dry.json' if suffix=='dry' else 'crosscheck-full.json')
  err=w/f'crosscheck-full-{suffix}.stderr'
  with out.open('w') as f, err.open('w') as e:r=subprocess.run(base+extra,stdout=f,stderr=e)
  try:d=json.loads(out.read_text())
  except Exception as ex:d={'success':False,'error':{'code':'LOCAL.OUTPUT','message':str(ex)}}
  if not d.get('success'):
   summary.append({'record':rid,'phase':suffix,'exit':r.returncode,'error':d.get('error')});break
  if suffix=='full':
   data=d['data'];summary.append({'record':rid,'success':True,'pairs':data.get('pairs'),'requests':data.get('requests'),'skipped':data.get('skipped',[])})
  print(json.dumps({'record':rid,'phase':suffix,'success':d.get('success'),'exit':r.returncode}),flush=True)
Path('.sc/judge-jev/batches/batch-3/full-crosscheck-summary.json').write_text(json.dumps(summary,indent=2)+'\n')
