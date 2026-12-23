import hashlib,json
from pathlib import Path
p=Path('.sc/judge-jev/review/branch-scopes'); out=p/'REQ-BDC-1106'; path=out/'cross-record-review.json'; old=path.read_bytes(); prior=out/'cross-record-review-v1.json'
if prior.exists(): assert prior.read_bytes()==old
else: prior.write_bytes(old)
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
assert sha(p/'index-v2.json')=='8c66a4f486fb17b242c5b68edddc0826a0e05f4c92a254003c83d35326922ede'
assert sha(p/'definitions-v2.ttl')=='de0b288f18f833a5ffabdf98a78ac3239246f4898daf25187157a545005f2c6a'
a=json.loads((p/'index.json').read_text());b=json.loads((p/'index-v2.json').read_text()); a={r['id']:r for r in a['requirements']+a['decisions']};b={r['id']:r for r in b['requirements']+b['decisions']}
d1=json.loads((p/'definitions-by-record.json').read_text())['by_record'];d2=json.loads((p/'definitions-by-record-v2.json').read_text())['by_record'];delta=json.loads((p/'v1-v2-delta.json').read_text());changed=delta['changed_objects_or_contexts'];unchanged=delta['unchanged_objects_and_contexts'];assert len(changed)==6 and len(unchanged)==31
for r in unchanged:assert a[r]==b[r] and d1[r]==d2[r]
assert sorted(r for r in b if a[r]!=b[r] or d1[r]!=d2[r])==sorted(changed)
raw=json.loads((out/'crosscheck-v2-delta.json').read_text());assert raw['success'] and raw['data']['dry_run']==False and not raw['data']['skipped'];e=raw['data']['entries'];assert {r['partner'] for r in e}==set(changed)
notes={
'ADR-BDC-1105':'The updated decision limits uncached forwarding to configured remote sc-bd-http and returns db_unavailable under sc-bd-cli. REQ-1106 specifies advertised token content, not transport selection or guaranteed request success. Its positive online union neither mandates CLI forwarding nor changes cached local behavior.',
'REQ-BDC-1105':'The full object is unchanged; refreshed attached terms preserve explicit branch roots and the database-only default alias. Context remains exempt from the project header check, while project.enforce still advertises the non-exempt request guard. No conflicting context token or branch-wide aggregation duty is introduced.',
'REQ-BDC-1111':'The full object is unchanged and refreshed Dolt-branch term still means a database branch. Retention, deletion and offline read closure remain independent from capability advertisement. Advertising list/get/ready/blocked does not prescribe retention or include all bd rows.',
'REQ-BDC-1120':'The updated cached-operation-only lifecycle includes context as a cached read. Context may open/reopen its mount file and still advertise the cached baseline and online bd union. Forwarded requests do not drive the lifecycle; REQ-1106 imposes no contradictory file event.',
'REQ-BDC-1123':'The updated refused-offline-claim behavior distinguishes existing current row from 404 deletion and retains rows with pending work or open conflicts. Both outcomes are compatible with advertising claim capability: advertisement does not promise upstream acceptance or permanent row retention.',
'REQ-BDC-1126':'The updated rules apply only after mount/project/protocol validation, forward only under sc-bd-http when reachable, return 503 under CLI/unreachable and 404 for undefined operations. These describe operation responses, while REQ-1106 describes capability advertisement. The cached baseline and positive online bd-token union impose no competing response or forwarding duty.'}
x=json.loads(old);x.update({'snapshot':'branch-scopes V2 final snapshot','review_complete_for_snapshot':True,'accepted':False,'status':'Complete cross-record review for final V2; no unresolved findings; phase acceptance belongs to parent','index_sha256':sha(p/'index-v2.json'),'definitions_sha256':sha(p/'definitions-v2.ttl'),'pending_final_snapshot_delta':[]})
for pair in x['pair_readings']:
 r=pair['pair'][1]
 if r in changed:
  pair.update({'reading':notes[r],'snapshot':'V2 delta manually reread full object and all attached definition bodies','attached_definitions_read':len(d2[r]),'full_object_sha256':hashlib.sha256(json.dumps(b[r],sort_keys=True).encode()).hexdigest(),'source':'index-v2.json imported full object and definitions-by-record-v2.json attachment bodies'})
 else: pair['snapshot']='V1 review carried forward by verified full-object and attached-definition equality'
x['lineage']={'v1_report':str(prior),'v1_report_sha256':sha(prior),'v1_index_sha256':sha(p/'index.json'),'v1_definitions_sha256':sha(p/'definitions.ttl'),'v2_index_sha256':sha(p/'index-v2.json'),'v2_definitions_sha256':sha(p/'definitions-v2.ttl'),'delta_proof':str(p/'v1-v2-delta.json'),'delta_proof_sha256':sha(p/'v1-v2-delta.json'),'equality_independently_verified':True,'unchanged_A':'REQ-BDC-1106','unchanged_peers':sorted(set(unchanged)-{'REQ-BDC-1106'}),'changed_peers_reread':changed,'equality_scope':'Complete imported record JSON objects and complete ordered attached term/body lists, not Markdown or title/statement-only comparisons.'}
x['delta_crosscheck']={'success':True,'pairs':raw['data']['pairs'],'requests':raw['data']['requests'],'skipped':[],'unique_peers':6,'probability_leads':[],'rawpaths':{'dry':str(out/'dry-run-v2-delta.json'),'actual':str(out/'crosscheck-v2-delta.json')}}
x['context_policy']='V1: all37 full imported objects and293 attached term bodies manually read. V2: all6 changed peers manually reread whole with71 attached term bodies; remaining30 peers plus A verified identical full imported objects and attached term/body lists. No Markdown used for peer context.'
x['source_coverage']['v2_recheck']='Both source obligations and exact cached tokens remain covered; A and its attached definitions are byte-structurally equal as parsed exports. HTTP-only forwarding and CLI503 do not add an advertisement or synchronous-fetch obligation.'
x['known_peer_fixes_reviewed']=[{'record':r,'status':'reviewed; no concrete REQ1106 pair conflict','resolution':notes[r]} for r in ['ADR-BDC-1105','REQ-BDC-1120','REQ-BDC-1123','REQ-BDC-1126']]
x['rawpaths'].update({'index':str(p/'index-v2.json'),'definitions':str(p/'definitions-v2.ttl'),'attached_definition_export':str(p/'definitions-by-record-v2.json'),'freeze':str(p/'freeze.json'),'v1_report':str(prior),'v1_v2_delta':str(p/'v1-v2-delta.json'),'v2_delta_crosscheck':str(out/'crosscheck-v2-delta.json')})
# derive exact attachment count rather than relying on a manually copied total
x['context_policy']=x['context_policy'].replace('with71 attached term bodies',f"with{sum(len(d2[r]) for r in changed)} attached term bodies")
path.write_text(json.dumps(x,indent=2)+'\n');print(json.dumps({'manifest':str(path),'sha256':sha(path),'changed_peers':len(changed),'unchanged_peers':len(unchanged)-1,'delta_pairs':len(e),'delta_attached_definition_bodies':sum(len(d2[r]) for r in changed),'findings':len(x['findings']),'accepted':False}))
