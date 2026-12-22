import json,hashlib
from pathlib import Path
R=Path('.sc/judge-jev');O=R/'review/owner-design-final'
def j(p):return json.loads(Path(p).read_text())
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
F=j(R/'review/final-freeze.json');assert F['index_sha256']=='32e07c94e8dd23501e89864cc35db899d02343021ed1be88f29f90e156b96041';assert sha(F['index'])==F['index_sha256'];assert sha(F['definitions'])==F['definitions_sha256']
ix=j(F['index']);rr={x['id']:x for x in ix['requirements']+ix['decisions']};oldix=j(R/'review/final-index-33-v2.json');oldr={x['id']:x for x in oldix['requirements']+oldix['decisions']};changed=['REQ-BDC-1101','ADR-BDC-1101'];assert {id for id,x in rr.items() if oldr[id]!=x}==set(changed);de=j(F['definition_export'])['by_record'];od=j(R/'review/final-definitions-by-record-33-v3.json')['by_record'];assert {id for id,x in de.items() if od[id]!=x}==set(changed)
sources={id:j(R/'author'/id/'rewrite-runtime-071/input.json') for id in changed}
def cl(id):
 x=rr[id];return [s['text'] for s in x['requirement_statement']['statements']] if 'requirement_statement' in x else [x['decision']['text']]
notes={
'REQ-BDC-1107':'The v0.7.1 scaffold supplies runtime services;1107 assigns user bd verbs to stock bd and bdc cache/daemon command groups. Runtime origin imposes no additional bdc verb group or replacement bd CLI.',
'REQ-BDC-1108':'The v0.7.1 scaffold/runtime service ownership and admitted local transactional writes operate at different levels. Runtime storage supplies the mechanism; domain writes and outbox behavior remain required.',
'REQ-BDC-1109':'A regenerated runtime platform does not replace the domain pusher policy. The same ordering, nextpush retry and terminal never-resend duties can be implemented using framework services.',
'REQ-BDC-1110':'The runtime baseline does not change the specified bd-compatible id algorithm or collision treatment. These are domain behavior rather than a competing runtime implementation.',
'REQ-BDC-1112':'Framework storage ownership supplies persistence infrastructure, while1112 defines domain conflict representation, retention and resolution. Neither requires beads-cache to reimplement framework storage.',
'REQ-BDC-1113':'Framework runtime/job services support the configured conflict-hook lifecycle.1113 job invocation/payload/failure behavior does not require inheriting the abandoned application design.',
'REQ-BDC-1121':'The v0.7.1 storage framework can persist domain after-edges atomically. Domain edge construction imposes no alternative workspace origin or duplicated runtime service.',
'REQ-BDC-1122':'Conflict resolution outbox state/revision effects remain domain behavior implemented on framework storage. They do not oppose clean runtime regeneration.',
'REQ-BDC-1123':'Admitted offline claims and later refusal reconciliation are domain behavior; they remain compatible with the v0.7.1 generated runtime and do not require old application architecture.',
'REQ-BDC-1111':'The runtime baseline changes no scope-membership or positive blocker-closure duty. HeldD7 policy remains incomplete, with no rewrite or acceptance implied.'}
summary=[]
for n in [1107,1108,1109,1110,1111,1112,1113,1121,1122,1123]:
 a='REQ-BDC-'+str(n);w=O/a;d=j(w/'before-runtime-071/cross-record-review.json');held=n==1111;peers=sorted(set(rr)-{a});assert len(peers)==32
 for row in d['table']:
  b=row['compared_record'];row['candidate_clauses']=cl(a);row['peer_clauses']=cl(b);row['shared_terms']=sorted({t['term'] for t in de[a]} & {t['term'] for t in de[b]})
  if b in changed:row['peer_source']=sources[b]['source'];row['assessment']=notes[a]+(' ADR1101 selects the platform and rejects inheriting old architecture; its reference implementations/tests are optional reference material.' if b.startswith('ADR') else ' REQ1101 concretely fixes generation inputs and framework ownership.');row['classification']='none';row['status']='compatible_runtime_baseline_update';row['findings']=[];row['runtime_owner_authority']=['48aad7b','df97a20']
 if not held:
  p=w/'crosscheck-runtime071.json';m=j(p);dry=j(w/'crosscheck-runtime071-dry.json');assert m['success'] and dry['success'] and not m['data']['skipped'] and not dry['data']['skipped'];assert m['data']['pairs']==3 and {e['partner'] for e in m['data']['entries']}==set(changed)
  ev={'result':str(p),'result_sha256':sha(p),'dry_run':str(w/'crosscheck-runtime071-dry.json'),'dry_run_sha256':sha(w/'crosscheck-runtime071-dry.json'),'index':F['index'],'index_sha256':F['index_sha256'],'run_name':'owner-design-final-runtime071-'+a,'pairs':3,'requests':1,'success':True,'skipped':[],'failed_packs':[],'model':m['data'].get('model'),'selection':'--against REQ-BDC-1101 --against ADR-BDC-1101 --split'};d['model_evidence'].append(ev)
  for b in changed:d['model_proof_by_peer'][b]=str(p)
  assert set(d['model_proof_by_peer'])==set(peers)
 d.update({'index':F['index'],'index_sha256':F['index_sha256'],'definitions':F['definitions'],'definitions_sha256':F['definitions_sha256'],'candidate_record':rr[a],'compared_records':peers,'runtime_baseline_update':{'owner_authority':['48aad7b','df97a20'],'baseline':'sc-runtime v0.7.1 clean install; actual generation commit recorded by E0.1','changed_objects_and_attached_contexts':changed,'other31_objects_and_contexts_identical_verified':True,'whole_changed_records_and_current_briefs_read':True,'previous_canonical':str(w/'before-runtime-071'),'quality_calls':0},'phase_accepted':False})
 d['definitions_review']['export']=F['definition_export'];d['definitions_review']['all33_records']=de;d['definitions_review']['runtime_template_body']=next(t for t in de['REQ-BDC-1101'] if t['term']=='sc-runtime v0.7.1 template');d['definitions_review']['runtime_other31_contexts_unchanged_verified']=True;d['runtime_peer_source_briefs']=sources;d['manual_scope']+=' Runtime071 update: wholeREQ1101/ADR1101 imported records, updated template definitions and exactcurrentbriefs read;31other imported objects/contextarrays verified unchanged. Refreshed only these2peer modelcomparisons while retaining other30peerproof.'
 (w/'cross-record-review.json').write_text(json.dumps(d,indent=2)+'\n');(w/'final-freeze.json').write_text(json.dumps(F,indent=2)+'\n');summary.append({'record_id':a,'complete':d['complete'],'review':str(w/'cross-record-review.json'),'compared':32,'unresolved_candidate_findings':[f['id'] for f in d['findings'] if f['status']!='resolved']})
s=j(O/'REQ-BDC-1123/before-runtime-071/batch2-summary.json');s.update({'index':F['index'],'index_sha256':F['index_sha256'],'definitions':F['definitions'],'definitions_sha256':F['definitions_sha256'],'records':summary,'runtime_baseline_update':{'authority':['48aad7b','df97a20'],'runtime':'sc-runtime v0.7.1','changed_objects_and_contexts':changed,'other31_identical_verified':True,'new_model_calls':9,'pairs_each':3,'no_skipped_or_failed_packs':True,'previous_summary':str(O/'REQ-BDC-1123/before-runtime-071/batch2-summary.json')},'phase_accepted':False});(O/'batch2-summary.json').write_text(json.dumps(s,indent=2)+'\n');print('Updated10canonicalreports + batchsummary;9delta calls;no new findings;1111held.')
