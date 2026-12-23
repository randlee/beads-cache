import json,hashlib
from pathlib import Path
W=Path('.sc/judge-jev/author/REQ-BDC-1126/rewrite-branch-scopes-v3');x=json.loads((W/'input.json').read_text());f=Path(x['file']);gate=json.loads((W/'gate.json').read_text());g=gate['data']['records'][0];assert gate['success'] and g['pass'] and g['comparable']
runs=[json.loads((W/f'r{n}.json').read_text()) for n in range(1,4)]; identities=[]
for r in runs:
 assert r['success'] and r['data']['dry_run'] is False
 z=r['data']['results'][0];identities.append({'record':z['record'],'tree_sha256':z['tree']['sha256'],'definitions':z['definitions']})
assert identities[0]==identities[1]==identities[2]
idx=json.loads((W/'index.json').read_text());rr=next(r for r in idx['requirements'] if r['id']==x['record_id']);ss=rr['requirement_statement']['statements'];assert len(ss)==3
for s in ss:assert "has passed the daemon's mount, project and protocol validation" in s['text']
identity={'identical':True,'actual_live_runs':3,'dry_run':False,'identity':identities[0],'input_files_sha256':{str(p):hashlib.sha256(p.read_bytes()).hexdigest() for p in [W/'index.json',W/'definitions.ttl',W/'providers.ttl']}}
(W/'input-identity.json').write_text(json.dumps(identity,indent=2)+'\n')
(W/'doctor.json').rename(W/'doctor-initial-invocation-error.json');(W/'doctor-private.json').rename(W/'doctor.json')
q={'record_id':x['record_id'],'outcome':'quality-ready','accepted':False,'file':x['file'],'sha256':hashlib.sha256(f.read_bytes()).hexdigest(),'source':x['source'],'index':str(W/'index.json'),'gate':str(W/'gate.json'),'definitions':[str(W/'definitions.ttl'),str(W/'providers.ttl')],'raw_results':[str(W/f'r{n}.json') for n in range(1,4)],'verdicts':g['verdicts'],'lowest_gating_median':g['lowest']['median'],'borderline':g['borderline'],'actual_three_run_input_identity':str(W/'input-identity.json'),'render_count':1,'edits_after_first_candidate':0,'private_doctor':str(W/'doctor.json'),'provider_dependencies':['Canonical V1 frozen definitions.ttl; cached read/write operation definitions reused without modification'],'cross_record_review':{'complete':False,'reason':'Parent coordinates final combined-corpus review after all fresh candidates are quality-ready; old review is superseded by the source correction.'},'blocking_question':None,'validation_precedence':{'all_three_rules_explicit':True,'source_commit':'cfdad44','previous_finding':'F1126-001; final combined-corpus review must verify resolution'},'private_index_records':len(idx['requirements'])+len(idx['decisions'])}
(W/'quality-ready.json').write_text(json.dumps(q,indent=2)+'\n')
print(json.dumps({k:q[k] for k in ['outcome','sha256','verdicts','lowest_gating_median','borderline','private_index_records']},indent=2));print('manifest_sha256',hashlib.sha256((W/'quality-ready.json').read_bytes()).hexdigest())
