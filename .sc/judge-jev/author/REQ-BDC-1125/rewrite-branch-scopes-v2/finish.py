# /// script
# dependencies = ["rdflib"]
# ///
import json,hashlib
from pathlib import Path
from rdflib import Graph
w=Path('.sc/judge-jev/author/REQ-BDC-1125/rewrite-branch-scopes-v2');b=json.loads((w/'input.json').read_text());sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
gate=json.loads((w/'gate.json').read_text())['data']['records'][0];assert gate['pass'] and gate['comparable'] and gate['verdicts']==['yes']*3
runs=['REQ-BDC-1125-branch-scopes-v2-r'+str(n) for n in (1,2,3)];events={r:[] for r in runs}
for line in (Path.home()/'.sc-agent/logs/judge-jev.log.jsonl').open():
 if not any(r in line for r in runs):continue
 e=json.loads(line);f=e.get('fields',{});r=f.get('run')
 if r in events and e.get('action')=='request' and f.get('dry_run') is False:events[r].append(f)
assert all(len(v)==5 for v in events.values()),{r:len(v) for r,v in events.items()}
identities=[sorted((e['item_id'],e['node'],e['request_sha256'],e['tree_sha256']) for e in events[r]) for r in runs];assert identities[0]==identities[1]==identities[2]
for n in (1,2,3):assert json.loads((w/f'r{n}.json').read_text())['data']['dry_run'] is False
(w/'input-identity.json').write_text(json.dumps({'verified':True,'source':'Actual judge-jev request log events','run_names':runs,'requests_per_run':5,'identities':dict(zip(runs,identities))},indent=2)+'\n')
scope=w/'doctor-scope'; sd=scope/'.sc/judge-jev';sd.mkdir(parents=True,exist_ok=True);Graph().parse(w/'providers.ttl').parse(w/'definitions.ttl').serialize(sd/'definitions.ttl',format='turtle')
for link,dest in [(scope/'docs',Path('docs').resolve()),(sd/'author',Path('.sc/judge-jev/author').resolve()),(sd/'batches',Path('.sc/judge-jev/batches').resolve())]:
 if not link.exists():link.symlink_to(dest,target_is_directory=True)
ready={'record_id':b['record_id'],'outcome':'quality-ready','provisional_only':True,'accepted':False,'file':b['file'],'sha256':sha(b['file']),'source':b['source'],'owner_clarification':'454b920 / 01MAGRAN9056Y24128VSTE6BZV','index':str(w/'index.json'),'index_sha256':sha(w/'index.json'),'gate':str(w/'gate.json'),'definitions':[str(w/'definitions.ttl'),str(w/'providers.ttl')],'definitions_sha256':{f:sha(w/f) for f in ['definitions.ttl','providers.ttl']},'raw_results':[str(w/f'r{n}.json') for n in (1,2,3)],'verdicts':gate['verdicts'],'lowest_gating_median':gate['lowest']['median'],'borderline':gate['borderline'],'comparable':gate['comparable'],'render_count':1,'record_edits_after_quality':0,'input_identity_verified':True,'input_identity_evidence':str(w/'input-identity.json'),'cross_record_review':{'complete':False,'reason':'Parent coordinates final V3 after REQ-BDC-1106 and REQ-BDC-1125 are quality-ready; prior V2 evidence retained.'},'blocking_question':None,'doctor':str(w/'doctor.json')}
(w/'quality-ready.json').write_text(json.dumps(ready,indent=2)+'\n');print('Actual input identity verified: 5 requests per run, equal request hashes; provisional manifest written')
