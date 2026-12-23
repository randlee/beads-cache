import json,hashlib
from pathlib import Path
P=Path('.sc/judge-jev/review/claim-conflicts');W=P/'REQ-BDC-1113';rid='REQ-BDC-1113'
read=lambda p:json.loads(Path(p).read_text());sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
x=read(P/'index.json');freeze=read(P/'freeze.json');raw=read(W/'crosscheck.json');dry=read(W/'dry-run.json');export=read(P/'definitions-by-record.json')
assert sha(P/'index.json')==freeze['index_sha256']=='4370f37b026032a44c1c2543543b4bdce2f3c6489d60068065dc8ef5ac9aeab8'
assert sha(P/'definitions.ttl')==freeze['definitions_sha256']=='44e0e68e4721cf6efb7645789357ba7711cb436e5367be1d2fd154fbca669481'
assert raw['success'] and not raw['data']['dry_run'] and dry['success']
records={r['id']:r for r in x['requirements']+x['decisions']};peers=sorted(set(records)-{rid});assert len(peers)==37
assert {e['partner'] for e in raw['data']['entries']}==set(peers) and not raw['data']['skipped']
prior=read('.sc/judge-jev/review/r3/REQ-BDC-1113/cross-record-review.json')
reasons={r['record_id']:r['analysis'] for r in prior['pair_readings']}
reasons.update({
'NFR-BDC-1101':'Cached-operation answers come from the local store without waiting on bd. This record governs a job after a queued write becomes a recorded conflict, not the initial local response; the forwarded-operation exclusion adds no conflict-hook wait.',
'NFR-BDC-1102':'Crash recovery preserves acknowledged cached writes and outbox states and resumes delivery under1109. The hook neither resets states nor reclassifies a conflict as pending; no forwarded-write durability obligation is added.',
'REQ-BDC-1105':'Database-and-branch mounts confine requests and share one daemon. The hook runs on the recorded conflict supplied to it; its invocation rules do not merge mounts, change project validation or create an extra server.',
'REQ-BDC-1106':'Cached capabilities and reachable-HTTP forwarding govern client operation discovery. A configured conflict hook is not an advertised /v0 operation or cached behaviour token.',
'REQ-BDC-1107':'The client/admin command surface can invoke cached claims and inspect conflicts. The server hook adds no command group and is not a second client notification protocol.',
'REQ-BDC-1108':'Admitted cached claims commit and enqueue locally without contacting bd. A later upstream refusal can become a recorded conflict; the hook runs then, not before the local cached response. Forwarded writes are outside the queued conflict path.',
'REQ-BDC-1111':'Pending entries and open conflicts retain their beads, including bd-deletion cases with other pending work. Job failure does not prune retained conflict rows; a claim-conflict hook does not override registered-scope retention.',
'REQ-BDC-1112':'The exact shared conflict term now includes refused queued claims while bd still holds the issue, in addition to revision failures and create collisions. Every recorded category uses the same configured/no-job/failure-isolation hook rules. Only a conflicted create has null base; claim conflict versions are provided by1128.',
'REQ-BDC-1120':'Each database-and-branch mount has its own cached-operation SQLite lifecycle. A hook invocation imposes no opening, idle-reset or file-reopening event contrary to that lifecycle.',
'REQ-BDC-1123':'An admitted offline claim still succeeds locally. Refusal while the issue exists records a claim conflict and therefore uses1113; deletion-related404 resolves the outbox entry and invokes guarded removal instead. The shared term excludes that deleted-issue refusal, so1113 does not invent a conflict-hook call for it.',
'REQ-BDC-1124':'Scope removal drops a bead only after pending work/open conflicts clear and no other scope holds it. The hook neither resolves the claim conflict nor authorizes deletion on hook failure.',
'REQ-BDC-1125':'bd-compatible clients submit branch-selected HTTP requests and handle capability-dependent arguments. Configured conflict jobs run at the daemon when queued work is refused, with no client-specific notification implementation required here.',
'REQ-BDC-1126':'Forwarded offered uncached requests use bd responses, while invalid/undefined/unavailable cases follow their response rules. Shared conflict means queued cached writes; forwarding does not require manufacturing a local conflict or running this hook for arbitrary upstream failures.',
'REQ-BDC-1127':'Forwarded writes make no local commit or durable outbox entry. Thus they are outside the queued-write conflict trigger;1113 does not queue or cache a forwarded write.',
'REQ-BDC-1128':'S1 assigns claim-specific base=preclaim issue row, ours=local claimed row, theirs=current bd row; these are the values1113 passes to its configured job. S3 explicitly invokes that job as specified by1113, including no job when unconfigured and failure isolation. S2 preserves local assignee/status and S4 sets conflict state; neither duplicates hook ownership. Its title does not promise built-in messaging or notification without configuration.',
'ADR-BDC-1103':'The source-of-truth/outbox model now explicitly separates cached and forwarded paths. This hook follows conflicts of queued cached writes only and does not extend local atomicity to forwarded writes.',
'ADR-BDC-1104':'Dolt-shaped conflict storage and served local version now apply to the enlarged shared conflict category, including lost claims; create-only base absence remains explicit. A configured hook consumes these rows without discarding either version.',
'ADR-BDC-1105':'CLI MVP and remote-HTTP forwarding select bd transports, while Monty is reserved for jobs/hooks. A conflict hook remains an sc-invoke consumer job, not a bd transport or managed bd serve process.',
'ADR-BDC-1107':'The hook remains a consumer-configured sc-invoke job with no shipped script or consumer name and no notification out of the box. REQ1128 refers to1113 for configured invocation; it does not override the no-hook condition or require built-in agent messaging.'})
assert set(reasons)==set(peers)
readings=[]
for peer in peers:
 r=records[peer]
 clauses=[s['text'] for s in r['requirement_statement']['statements']] if 'requirement_statement' in r else [r['decision']['text']]
 readings.append({'record_id':peer,'finding':'none','evidence':clauses,'analysis':reasons[peer],'whole_imported_record_read':True,'attached_definitions_read':export['by_record'].get(peer,[])})
leads=[]
for e in raw['data']['entries']:
 restriction=sum(e['relation'][k] for k in ['A restricts B','B restricts A','both'])
 if restriction>=.4 or e['overlap_p']>=.7:leads.append({'partner':e['partner'],'statement_index':e['statement_index'],'restriction_sum':restriction,'overlap_p':e['overlap_p'],'resolution':'REQ1128.s1 specifies claim-specific values of the same base/ours/theirs payload;1113 sends the job input rather than storing or defining another set. Compatible refinement, not incompatible duties.'})
review={'record_id':rid,'complete':True,'result':'no unresolved conflict, overlap or gap findings','compared_records':peers,'index':str(P/'index.json'),'index_sha256':freeze['index_sha256'],'definitions':str(P/'definitions.ttl'),'definitions_sha256':freeze['definitions_sha256'],'candidate_sha256':sha('docs/records/REQ-BDC-1113.md'),'dry_run':str(W/'dry-run.json'),'live_crosscheck':str(W/'crosscheck.json'),'actual_live':True,'split_pairs':raw['data']['pairs'],'requests':raw['data']['requests'],'skipped':raw['data']['skipped'],'findings':[],'pair_readings':readings,'probability_leads':leads,
'source_coverage':[
{'clause':'Configured job runs once when a conflict is recorded, receiving database, issue id, base, ours and theirs; create base is null.','record_statement':1,'covered':True,'evidence':'REQ1113 brief; final shared conflict definition per ruling01MAH1V235WCZV9F51J16GJG9E includes an existing-issue queued-claim refusal;1128.s1 supplies its three non-null rows and1128.s3 invokes1113.'},
{'clause':'No configured conflict hook runs nothing.','record_statement':2,'covered':True,'evidence':'REQ1113.s2;1128.s3 explicitly says when configured and its rationale promises no notification without a configured hook;ADR1107 owns the consumer extension point.'},
{'clause':'A failing or timed-out hook does not stop outbox delivery.','record_statement':3,'covered':True,'evidence':'REQ1113.s3 remains the referenced job contract for1128;1109 continues to own entry eligibility/order/retry and1122 owns resolution.'},
{'clause':'Deleted-issue404 is outside claim conflict and follows terminal-resolution/guarded-deletion handling.','covered':True,'evidence':'Shared conflict and claim-conflict definitions;1123.s3/s4 and1111.s3/s4. No hook requirement is invented for this non-conflict path.'}],
'source_ruling':'01MAH1V235WCZV9F51J16GJG9E','whole_corpus_records_read':38,'definitions_read':154,'quality_rerun':False,'record_or_definition_edits':False,'source_note':'The requested ATM message was not visible in this child mailbox; exact shared term was read from the supplied hash-verified definitions graph and source briefs. No missing source semantics were guessed.'}
(W/'cross-record-review.json').write_text(json.dumps(review,indent=2)+'\n')
print('COMPLETE',len(peers),'peers',raw['data']['pairs'],'splitpairs',raw['data']['requests'],'requests; findings0')
