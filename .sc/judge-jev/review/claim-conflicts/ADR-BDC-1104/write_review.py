import json,hashlib
from pathlib import Path
w=Path('.sc/judge-jev/review/claim-conflicts/ADR-BDC-1104')
frozen=json.load(open('.sc/judge-jev/review/claim-conflicts/freeze.json'))
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
assert frozen['index_sha256']=='4370f37b026032a44c1c2543543b4bdce2f3c6489d60068065dc8ef5ac9aeab8'
assert frozen['definitions_sha256']=='44e0e68e4721cf6efb7645789357ba7711cb436e5367be1d2fd154fbca669481'
assert sha(frozen['index'])==frozen['index_sha256'];assert sha(frozen['definitions'])==frozen['definitions_sha256']
x=json.load(open(frozen['index']));records={r['id']:r for r in x['requirements']+x['decisions']};rid='ADR-BDC-1104';peers=sorted(set(records)-{rid})
actual=json.load((w/'crosscheck.json').open());dry=json.load((w/'dry-run.json').open())
assert actual['success'] and not actual['data']['dry_run'];assert dry['success'] and dry['data']['dry_run']
assert len(records)==38 and len(peers)==37 and not x['diagnostics']['issues']
assert set(e['partner'] for e in actual['data']['entries'])==set(peers)
assert actual['data']['pairs']==len(actual['data']['entries'])==93 and not actual['data']['skipped']
notes={
'NFR-BDC-1101':'Cached reads and writes answer locally without waiting on bd. The ADR serves the local version while a conflict remains open; forwarding has no local conflict outbox and is outside this responsiveness guarantee.',
'NFR-BDC-1102':'Durability preserves cached writes and their outbox states across restart. Storing unresolved conflict versions neither resets those states nor causes refused entries to be resent.',
'NFR-BDC-1103':'The ADR introduces no timing, polling, race or load dependence. Its row-retention decisions can be verified with controlled stored rows and explicitly driven outcomes.',
'REQ-BDC-1101':'Using framework runtime services is compatible with domain-owned conflict data; the conflict model does not replace daemon, transport or storage framework code.',
'REQ-BDC-1102':'Pinned bd schema/wire/fixture provenance is independent of how queued-write conflicts preserve local and bd rows. No additional protocol version is introduced.',
'REQ-BDC-1103':'The bd-v74 table/column-name rules and excluded materialized is_blocked state do not prohibit cache conflict rows; the ADR requires no old-schema migration.',
'REQ-BDC-1104':'The pinned bd /v0 contract remains the served protocol. Queued delivery conflicts occur after an admitted cached write has received its local answer, rather than changing the client handshake.',
'REQ-BDC-1105':'Database-and-branch confinement determines which local and bd versions are compared. The ADR does not merge branches, change mount identity or bypass project validation.',
'REQ-BDC-1106':'Capability advertisement distinguishes cached and forwarded behavior. The ADR applies to defined queued conflicts, not every upstream error or every advertised operation.',
'REQ-BDC-1107':'bdc cache administration and bd-compatible client commands can expose conflict-related data while the ADR defines internal preservation. No command group or command compatibility duty is changed.',
'REQ-BDC-1108':'Admitted cached writes commit with their outbox entry before later bd contact; preserving a delivery conflict is the subsequent path. Forwarded writes are explicitly excluded from this local-write duty.',
'REQ-BDC-1109':'A refused or precondition-failed entry is not sent again and blocks successors until resolved. Keeping both versions until resolution supplies the data for that transition and does not retry the refused claim.',
'REQ-BDC-1110':'An already-existing create is a conflict with absent base, preserving both distinct issue versions. The ADR does not alter the identifier after bd accepted its create.',
'REQ-BDC-1111':'Registered-scope retention and deletion rules expressly preserve beads with open conflicts. Removing a row bd deleted is guarded by other pending work/open conflicts; there is no conflicting instruction to discard an open conflict version.',
'REQ-BDC-1112':'The requirement operationalizes the ADR for the revised conflict category: revision failures, create collisions and refused queued claims while the issue still exists. Both now preserve the versions; absent base remains specific to creates.',
'REQ-BDC-1113':'A recorded claim conflict uses the configured conflict hook with the stored base/ours/theirs rows. Only a conflicted create carries base=null; unconfigured hooks run nothing and hook failure does not discard conflict versions or stop delivery.',
'REQ-BDC-1114':'Ready/blocked answers are computed from issues/dependencies, while conflict copies represent issue versions rather than materialized ready/blocked state.',
'REQ-BDC-1115':'Shared async backend method signatures and the sync feature remain unchanged by the domain conflict representation.',
'REQ-BDC-1116':'The CLI backend transports bd operations; the cache records resulting queued-write conflicts. No extra backend or alternate default transport is required.',
'REQ-BDC-1117':'The HTTP implementation remains remote-only and the daemon starts no bd serve process. Row preservation is independent of the chosen upstream transport.',
'REQ-BDC-1118':'The Python package is only an HTTP client. The ADR assigns row retention to the cache, not the Python package; its storage policy does not require Python cache/store/sync logic.',
'REQ-BDC-1119':'MCP generation comes from typed admin operations. The ADR chooses conflict semantics and adds no hand-written MCP tool or competing operation list.',
'REQ-BDC-1120':'Each database-and-branch mount retains its own SQLite file. Closing an idle file is not deleting its stored versions, and reopening supports continued conflict administration.',
'REQ-BDC-1121':'A dependent outbox entry remains pending while an after-edge prerequisite is in conflict. This complements preservation of that prerequisite conflict; no automatic discard, resolution or retransmission follows from the ADR.',
'REQ-BDC-1122':'Explicit resolution marks the conflicted entry resolved and rebases later guarded entries. The ADR retention interval ends at resolution; it does not require the refused claim to carry an expected revision or be resent.',
'REQ-BDC-1123':'An offline claim still succeeds locally. Refusal while the issue exists now enters the full conflict path, so the ADR keeps both versions. The deleted-issue 404 path is excluded by the exact shared conflict definition and instead resolves before guarded deletion.',
'REQ-BDC-1124':'Removing a named scope only drops a bead after pending work and open conflicts are gone, unless another scope retains it. This protects the ADR unresolved-version retention even after scope removal.',
'REQ-BDC-1125':'bd-compatible client messages and capability preflight govern requests and output, while the ADR governs stored queued delivery conflicts. No client cache/sync logic or wire-message change is imposed.',
'REQ-BDC-1126':'Offered uncached requests are forwarded unchanged only over reachable HTTP, while unavailable and undefined routes get their specified problems. They are not queued local writes and therefore do not become conflicts under this ADR solely from a forwarded refusal.',
'REQ-BDC-1127':'Forwarded writes create neither local commit nor outbox entry, so they are outside the shared definition of queued-write conflict. The ADR does not introduce a forbidden forwarded-write conflict outbox.',
'REQ-BDC-1128':'A refused queued claim while bd still holds the issue is an explicit specialization of the ADR conflict model. Its pre-claim local row is base, claimed local row is ours, current bd row is theirs; the local claim stays visible until resolution. State conflict and configured-hook execution preserve the full-conflict semantics without requiring a claim revision guard.',
'ADR-BDC-1101':'The runtime rewrite uses existing modules only as implementation/test references. This conflict model is an owner-specified domain decision, not imported legacy application design.',
'ADR-BDC-1102':'The one-daemon /v0 mounting policy and the conflict representation concern different boundaries. A conflict belongs to its addressed project/mount and neither decision requires crossing database or branch confinement.',
'ADR-BDC-1103':'The local source of truth for cached operations can diverge from bd; preserving refused queued claims follows that divergence model. Forwarded operations have no local outbox, consistently remaining outside queued conflict storage.',
'ADR-BDC-1105':'Both bd transports feed the same queued-write conflict semantics. Remote forwarding remains HTTP-only and no local bd serve supervision or Monty bd transport is introduced.',
'ADR-BDC-1106':'The three shared backend crates and async/default feature choices remain transport/API ownership decisions; the ADR does not move cache conflict persistence into each consumer or duplicate a backend trait.',
'ADR-BDC-1107':'The optional consumer-neutral hook can notify a resolver about the newly included claim conflict. The ADR positive consequence says a hook can notify, not that the product ships a script or promises notification without configured job.'}
assert set(notes)==set(peers)
def clauses(r):
 if 'requirement_statement' in r:return [s['text'] for s in r['requirement_statement']['statements']]
 return [r['decision']['text']]
readings=[{'candidate':rid,'peer':p,'finding':'none','governing_imported_clauses':clauses(records[p]),'assessment':notes[p]} for p in peers]
coverage=[
 {'source':'docs/plans/phase-e/record-briefs.json ADR-BDC-1104; ANC-014; source commit 36cdf946; exact shared-term ruling 01MAH1V235WCZV9F51J16GJG9E','clause':'Preserve base/ours/theirs and both versions until resolution; absent base only for conflicted creates','covered_by':'ADR decision and consequences; REQ-BDC-1112.s1-s3; REQ-BDC-1113.s1'},
 {'source':'Owner 2026-12-23 approval in REQ-BDC-1128 brief; exact shared-term ruling 01MAH1V235WCZV9F51J16GJG9E','clause':'A queued claim refused while bd still holds the issue is a full conflict, not a silent local overwrite','covered_by':'The revised conflict definition attached to this ADR; REQ-BDC-1128.s1-s4 specifies rows, visible assignee/status, configured hook and outbox state conflict'},
 {'source':'404 and duty rulings 01MAH1WPCM3DB5X0FAPE979EGP and 01MAH1Y98HNR6G1QCGJD03YGC9; REQ-BDC-1123 brief','clause':'Deletion-related 404 is not a claim conflict; resolve the claim entry, then perform guarded deletion','covered_by':'Revised conflict definition explicitly excludes absent-issue claim refusals; REQ-BDC-1123.s3-s4 and REQ-BDC-1111.s3-s4'},
 {'source':'ADR-BDC-1104 original conflict-model brief','clause':'No lost versions; familiar Dolt model; optional hook notification; unresolved accumulation, local divergence and extra row-storage costs','covered_by':'Context, positive and negative consequences; row tripling remains conditioned on an existing base'},
 {'source':'ADR-BDC-1104 original conflict-model brief','clause':'Reject last-writer-wins because it loses data and refuse-on-conflict because it blocks offline work','covered_by':'Alternatives Considered 1 and 2'}]
leads=[]
for e in actual['data']['entries']:
 r=e['relation']; restriction=sum(r.get(k,0) for k in ['A restricts B','B restricts A','both'])
 if restriction>=.4 or e['overlap_p']>=.7:leads.append({'entry':e,'restriction_sum':restriction,'finding':'none','assessment':notes[e['partner']]})
review={'record_id':rid,'complete':True,'outcome':'pass','compared_records':peers,'index':frozen['index'],'index_sha256':frozen['index_sha256'],'definitions':frozen['definitions'],'definitions_sha256':frozen['definitions_sha256'],'definition_ruling':frozen['definition_ruling'],'whole_imported_records_read':sorted(records),'attached_definitions_reviewed':True,'pairs':actual['data']['pairs'],'requests':actual['data']['requests'],'skipped':actual['data']['skipped'],'dry_run':str(w/'dry-run.json'),'crosscheck':str(w/'crosscheck.json'),'raw_paths':[str(w/'dry-run.json'),str(w/'crosscheck.json')],'findings':[],'pair_readings':readings,'source_coverage':coverage,'model_leads':leads,'quality_rejudged':False,'record_or_shared_definition_edits':False,'acceptance':'Complete semantic review; parent owns final package acceptance'}
(w/'cross-record-review.json').write_text(json.dumps(review,indent=2)+'\n')
print('Complete:',len(peers),'peers,',actual['data']['pairs'],'split pairs,',actual['data']['requests'],'live requests; no findings.')
