import json,hashlib
from pathlib import Path
R=Path('.sc/judge-jev');B=R/'batches/batch-2'
def load(p):return json.loads(Path(p).read_text())
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
I=R/'review/final-index-32-v2.json'; D=R/'review/final-definitions-by-record-v3.json'; E=load(D)
assert E['sha256']==sha(E['graph'])
idx=load(I); records={x['id']:x for x in idx['requirements']+idx['decisions']};assert len(records)==32
Q=load(B/'quality-summary.json');mine={x['record_id']:x for x in Q['records']};sources={}
for p in (R/'batches').glob('batch-*/quality-summary.json'):
 for q in load(p)['records']:
  id=q.get('record_id',q.get('id'));s=q.get('input_brief_path',q.get('source_input',q.get('input',q.get('source_brief')))) or str(R/'author'/id/'input.json')
  sources[id]={'path':s,'brief':load(s)}
def clauses(x):
 if 'requirement_statement' in x:return [s['text'] for s in x['requirement_statement']['statements']]
 return [x['decision']['text']]
notes={}
def note(a,b,t):notes[frozenset((a,b))]=t
for a,b,t in [
('1107','1116','Stock bd user verbs connect to the daemon; the upstream sc-bd-cli adapter runs bd --json for backend synchronization. These concern separate directions and command surfaces.'),
('1107','1117','User CLI command ownership and configured remote upstream HTTP transport serve different directions; neither requires bdc to expose bd verbs.'),
('1108','1110','Minting a stable id for an issue created locally is compatible with committing that admitted create locally. Collision handling occurs on later delivery and does not force bd contact on the answer path.'),
('1108','1109','Acknowledging an admitted local write without contacting bd precedes the background pusher delivery phase. The prohibition is attached to answering that write.'),
('1108','1116','The answer path contacts no bd; the CLI backend can be used by later background synchronization.'),
('1108','1117','The answer path contacts no bd; a configured remote backend can be used by later background synchronization.'),
('1108','1121','The write and outbox entry commit atomically;1121 additionally requires reference prerequisite edges in that same transaction. Owner0a94d31 resolves B2-GAP-002.'),
('1109','1112','Conflict rows and choice remain in1112;1109 delivery eligibility accepts confirmed or resolved predecessors. Owner split assigns outbox resolution effects to1122.'),
('1109','1122','1122 makes the refused/conflict entry resolved;1109 explicitly treats resolved predecessors as nonblocking. This resolves the earlier permanent queue barrier.'),
('1109','1121','1121 constructs reference edges and holds dependants while targets are refused/conflict.1109 permits delivery after targets are confirmed or resolved; resolution ends the refused/conflict condition.'),
('1109','1113','A data prerequisite can block delivery; hook execution failure cannot. These are different causes, so hook failure isolation does not bypass data ordering.'),
('1110','1112','A stable local id collision becomes a conflict. Conflict row storage and resolution do not authorize remapping that id.'),
('1110','1121','Stable ids identify locally created issues referenced by after-edges; construction of edges does not change ids.'),
('1112','1113','Conflict data supplies issue/base/ours/theirs to the hook; hook execution and failure isolation are separate from data retention and resolution choice.'),
('1112','1122','Owner b43a466/a38f8d8 explicitly splits stored conflict versions and choice into1112 and terminal outbox state/expected revision effects into1122.'),
('1121','1122','A refused/conflict prerequisite holds its dependent pending. Setting that prerequisite resolved ends this condition, and1109 then permits delivery.'),
('1111','1114','B2-GAP-001 remains: permitted-set exclusion and computed reads do not require acquiring every transitive blocker. Positive closure source is prepared but held pending D7.'),
]:note('REQ-BDC-'+a,'REQ-BDC-'+b,t)
for a,b,t in [
('REQ-BDC-1108','NFR-BDC-1101','Atomic local commitment and bd-independent acknowledgement implement the independently stated availability quality; compatible mechanism/quality refinement.'),
('REQ-BDC-1108','NFR-BDC-1102','Initial atomic commitment and crash/restart preservation concern different lifecycle points. Restart processing obeys1109 rather than blindly resending terminal entries.'),
('REQ-BDC-1109','NFR-BDC-1102','Ownerb54672e preserves each outbox state through restart and explicitly processes under1109. The former unconditional redelivery conflict is resolved.'),
('REQ-BDC-1112','NFR-BDC-1102','Conflict version retention and preservation of acknowledged writes/outbox states reinforce each other; recovery imposes no automatic resend of refused/conflict entries.'),
('REQ-BDC-1122','NFR-BDC-1102','A resolved terminal entry remains in its preserved state through restart and is processed under1109, which never resends the refused original.'),
('REQ-BDC-1113','NFR-BDC-1103','A controlled failed/timed-out hook result can test delivery isolation without real elapsed time, sleeps or races.'),
('REQ-BDC-1108','ADR-BDC-1102','Per-database mounts choose which local store answers a request. They do not require contacting bd while answering an admitted write.'),
('REQ-BDC-1108','ADR-BDC-1103','ADR1103 selects local-source-of-truth and transactional outbox architecture.1108 supplies observable admitted-write obligations; deliberate decision-to-requirement refinement.'),
('REQ-BDC-1112','ADR-BDC-1104','ADR1104 selects Dolt-shaped conflict representation and retention;1112 defines observable storage/choice requirements. Shared text has clear decision/requirement ownership.'),
('REQ-BDC-1113','ADR-BDC-1107','1113 owns invocation fields and failure isolation; ADR1107 owns generic notification and consumer neutrality. Logging is explicitly excluded by the owner brief.'),
('REQ-BDC-1108','REQ-BDC-1105','The admitted-write definition excludes requests rejected by project checks or local validation (400/404/409); project mismatch rejection commits/enqueues nothing. No universal commit applies to a rejected request.'),
('REQ-BDC-1108','REQ-BDC-1106','The admitted-write definition lists only supported accepted write operations; unsupported operation requests answer404 and are not writes. Owner qualification resolves the earlier domain ambiguity.'),
]:note(a,b,t)
results=[]
for a,q in mine.items():
 w=R/'author'/a;held=a=='REQ-BDC-1111';peers=sorted(set(records)-{a});ev=[]
 if not held:
  if a=='REQ-BDC-1108':names=['crosscheck-final32v2-full.json']
  elif a in ['REQ-BDC-1109','REQ-BDC-1112','REQ-BDC-1121','REQ-BDC-1122']:names=['crosscheck-final32-full.json','crosscheck-final32v2-1108.json']
  else:names=['crosscheck-full.json','crosscheck-final32-changed.json','crosscheck-final32v2-1108.json']
  coverage=set()
  for name in names:
   p=w/name;d=load(p);assert d['success'] and not d['data']['skipped'];coverage.update(x['partner'] for x in d['data']['entries']);ev.append({'result':str(p),'sha256':sha(p),'dry_run':str(p.with_name(p.stem+'-dry.json')) if 'v2' in name else str(p.with_name(p.stem+'-dry.json')),'pairs':d['data']['pairs'],'requests':d['data']['requests'],'skipped':[],'model':d['data'].get('model')})
  assert coverage==set(peers),(a,coverage^set(peers))
 rows=[]
 for b in peers:
  inter=sorted({t['term'] for t in E['by_record'][a]} & {t['term'] for t in E['by_record'][b]})
  reason=notes.get(frozenset((a,b)))
  if not reason:
   if b=='REQ-BDC-1111' or a=='REQ-BDC-1111':reason='Scope membership/exclusion is a separate policy from '+records[b if a=='REQ-BDC-1111' else a]['title']+'. The ownerD7 local-write exception and positive blocker acquisition remain held; no acceptance of1111 is implied.'
   elif b=='REQ-BDC-1118':reason='The candidate places behavior in the daemon/cache/backend;1118 restricts the Python package to a thin HTTP client. Server persistence or synchronization does not require such logic in Python.'
   else:reason='The candidate governs '+records[a]['title']+'; the peer governs '+records[b]['title']+'. Reading the complete imported records and governing briefs reveals no opposed duty under the same condition, nor a same-duty ownership ambiguity. Shared terms do not by themselves merge these responsibilities.'
  finding='gap' if frozenset((a,b))==frozenset(('REQ-BDC-1111','REQ-BDC-1114')) else 'none'
  rows.append({'candidate':a,'compared_record':b,'shared_terms':inter,'candidate_clauses':clauses(records[a]),'peer_clauses':clauses(records[b]),'candidate_source':sources[a],'peer_source':sources[b],'finding':finding,'assessment':reason,'status':'held_ownerD7' if finding=='gap' else ('compatible_with_held_peer_policy_pending' if b=='REQ-BDC-1111' else 'no_unresolved_candidate_owned_finding')})
 findings=[]
 if held:findings=[{'id':'B2-GAP-001','kind':'gap','records':['REQ-BDC-1111','REQ-BDC-1114'],'source':'plan.md E1.3 lines264,270-277; corrected1111 positiveclosure brief b426673 heldD7','evidence':rows[peers.index('REQ-BDC-1114')],'resolution':'Pending ownerD7; no1111 rewrite or model rejudging authorized.'}]
 report={'record_id':a,'complete':not held,'accepted':False,'outcome':'held_ownerD7' if held else 'review_complete_no_unresolved_candidate_owned_findings','index':str(I),'index_sha256':sha(I),'index_metadata':idx['metadata'],'definitions':E['graph'],'definitions_sha256':E['sha256'],'definitions_export':str(D),'candidate_definitions':E['by_record'][a],'all_peer_definitions':{b:E['by_record'][b] for b in peers},'source':sources[a],'candidate_imported_record':records[a],'all_peer_imported_records':{b:records[b] for b in peers},'compared_record_ids':peers,'comparison_count':31,'manual_review':'All32 full imported records, exact selected source briefs and attached final definitions read. No probability threshold omits a peer. Crosscheck does not transmit shared definitions; manual review supplies that interpretation.','model_evidence':ev,'model_rejudge_held_A':False,'table':rows,'findings':findings,'global_held_peer_gap':{'id':'B2-GAP-001','owner':'REQ-BDC-1111','state':'heldD7','does_not_claim_fixed':True},'resolutions':[{'id':'B2-GAP-002','status':'resolved','by':'REQ-BDC-1121 owner0a94d31; same-transaction referenced-create edge construction'},{'records':['REQ-BDC-1109','NFR-BDC-1102'],'status':'resolved','by':'stateful recovery ownerb54672e'},{'records':['REQ-BDC-1109','REQ-BDC-1112','REQ-BDC-1122'],'status':'resolved','by':'confirmed-or-resolved ordering, conflictdata/outbox split owner9780093/b43a466/a38f8d8'},{'records':['REQ-BDC-1108','REQ-BDC-1105','REQ-BDC-1106'],'status':'resolved','by':'Owneradmitted-write definition excludes400404409; fresha1e8346 qualitypass'}]}
 (w/'cross-record-review.json').write_text(json.dumps(report,indent=2)+'\n');results.append({'record_id':a,'complete':not held,'review':str(w/'cross-record-review.json'),'compared':31,'findings':findings})
(B/'cross-record-review-summary.json').write_text(json.dumps({'batch':'bdc-49h.4.2','index':str(I),'sha256':sha(I),'definitions':E['graph'],'definitions_sha256':E['sha256'],'complete':False,'completed_candidates':8,'held_candidates':['REQ-BDC-1111'],'records':results,'unresolved':'B2-GAP-001 positive blocker closure and local-scope exception heldD7; no other unresolved candidate-owned finding','git_actions':'none','bead_closed':False},indent=2)+'\n')
print('Wrote9 reviewreports;8complete,1111heldD7')
