import json,hashlib
from pathlib import Path
W=Path('.sc/judge-jev/review/claim-conflicts');R=W/'ADR-BDC-1107';rid='ADR-BDC-1107'
def read(p):return json.loads(Path(p).read_text())
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
index=read(W/'index.json');objects={r['id']:r for r in index['requirements']+index['decisions']};raw=read(R/'crosscheck.json');d=raw['data'];defs=read(R/'attached-definitions-read.json')['by_record']
assert sha(W/'index.json')=='4370f37b026032a44c1c2543543b4bdce2f3c6489d60068065dc8ef5ac9aeab8'
assert sha(W/'definitions.ttl')=='44e0e68e4721cf6efb7645789357ba7711cb436e5367be1d2fd154fbca669481'
assert raw['success'] and len(objects)==38 and not d['skipped']
peers=sorted(set(objects)-{rid});assert set(e['partner']for e in d['entries'])==set(peers)
notes={
'ADR-BDC-1101':'Regenerating on sc-runtime and taking framework-owned services supports sc-invoke job configuration. ADR1107 keeps consumer scripts outside product code without reviving inherited application design.',
'ADR-BDC-1102':'Inbound bd /v0 mounts do not prescribe conflict notification content or consumer names. A consumer hook remains independent of mount and protocol layout.',
'ADR-BDC-1103':'Transactional local writes can diverge from bd and require resolution; the extension hook provides configurable reactions without changing local completion/outbox ownership.',
'ADR-BDC-1104':'Its hook-can-notify consequence is conditional capability, not an unconditional product notification. The revised conflict definition includes lost claims, so preserving their rows and invoking configured hooks agrees.',
'ADR-BDC-1105':'Monty is allowed for scripted jobs and conflict hooks; rejecting monty-invoke as the ordinary bd backend transport does not prohibit consumer hook scripts.',
'ADR-BDC-1106':'Published backend crates and consumer-selectable transport dependencies do not embed consumer messaging or prescribe hook content; the same generic extension point can serve multiple consumers.',
'NFR-BDC-1101':'Cached requests answer locally without waiting on bd. Hooks run upon recording delivery conflicts and need not turn request completion into an upstream wait.',
'NFR-BDC-1102':'Persisting cached writes and their outbox states does not require shipping a hook script or builtin notification, and configured hook execution does not discard durable conflict state.',
'NFR-BDC-1103':'Hook invocation and configured argv can be tested with controlled invokers; ADR1107 imposes no timing-dependent test or polling requirement.',
'REQ-BDC-1101':'The framework supplies invocation/runtime services while the product supplies a consumer-neutral extension point and consumers supply scripts. No runtime service is reimplemented by the ADR.',
'REQ-BDC-1102':'Pinned bd schema, wire types and fixtures do not constrain the choice of consumer-specific hook actions or change the sc-invoke job model.',
'REQ-BDC-1103':'Schema table/column provenance and no materialized blocked state or legacy migration are compatible with stored local conflict versions and configured external actions.',
'REQ-BDC-1104':'Serving bd /v0 and stock bd connect acceptance does not require bd itself to observe local cache conflicts or run their hook scripts.',
'REQ-BDC-1105':'Database/branch confinement and project validation govern domain requests; hook inputs carry the conflict database under1113 without changing request routing or embedding a consumer.',
'REQ-BDC-1106':'Capability advertisement and HTTP-only upstream union are separate from configured notification jobs; the ADR adds no consumer-specific capability or wire token.',
'REQ-BDC-1107':'Cache and daemon admin groups coexist with consumer hook configuration. Exposing generic cache commands is not shipping a product notification script or naming a consumer.',
'REQ-BDC-1108':'Cached local commit/acknowledgement and atomic outbox insertion precede possible delivery conflicts; configurable hook invocation changes neither admission nor local write durability.',
'REQ-BDC-1109':'Delivery ordering and refusal nonresend remain regardless of hook success.1113 explicitly isolates hook failure from delivery; blocking one conflicted issue until resolution is delivery-state logic, not hook-caused suspension.',
'REQ-BDC-1110':'A create-ID collision is a recorded conflict and therefore uses the same configured generic hook; no new builtin recipient or message form is required.',
'REQ-BDC-1111':'Pending work and open conflicts protect rows from deletion. Consumer notification may request resolution but does not authorize dropping protected rows or override registered-scope retention.',
'REQ-BDC-1112':'The exact owner-authorized conflict definition now includes refused queued claims for existing issues. Its preserved base/ours/theirs storage supplies the generic hook data without defining consumer reaction policy.',
'REQ-BDC-1113':'This is the concrete execution contract for the ADR extension point: configured job once with conflict fields, no job when unconfigured, and failure isolation. Execution and consumer policy have clear separate ownership, so compatible refinement is not duplicate conflicting ownership.',
'REQ-BDC-1114':'Read-time ready/blocked computation and prohibition of stored materialized state do not require any particular hook action or consumer identifier.',
'REQ-BDC-1115':'Shared async backend trait and optional sync variant are transport/library boundaries; configured sc-invoke hook jobs need not alter that interface or embed notification logic there.',
'REQ-BDC-1116':'CLI backend invokes bd --json. The ADR does not replace this transport with a Monty script; hook execution remains a separate extension mechanism.',
'REQ-BDC-1117':'Using configured remote HTTP and never starting/supervising bd serve does not prohibit running a configured conflict hook job; the job does not become bd serve supervision.',
'REQ-BDC-1118':'Python remains an HTTP client with no cache/store/sync implementation; consumer-owned hooks can live in tooling outside product bindings without moving cache conflict logic into Python.',
'REQ-BDC-1119':'Generating administrative MCP tools from typed ops remains compatible with configurable hooks. ADR1107 prescribes no handwritten MCP tool or consumer-specific generated operation.',
'REQ-BDC-1120':'SQLite handle lifecycle is triggered by cached operations and is orthogonal to who configures hook scripts; no file is deleted merely because a notification is absent or fails.',
'REQ-BDC-1121':'Refused/conflict after-edge prerequisites keep dependents pending. A consumer hook can initiate resolution, but configured job success alone does not change the outbox ordering rules.',
'REQ-BDC-1122':'Resolving a conflict marks its entry resolved and rebases later guarded entries. Hook configuration and notification do not themselves constitute resolution or prescribe a chosen version.',
'REQ-BDC-1123':'Offline success remains local; a later refusal for an existing issue enters1128 conflict handling, while deletion404 resolves under guarded removal. Only the conflict branch invokes the configured1113 hook, with no unconditional notification promise.',
'REQ-BDC-1124':'Scope removal waits for pending work/open conflicts and other registrations. Hooks may notify a consumer but do not remove a scope, drop protected beads or bypass retention guards.',
'REQ-BDC-1125':'bd-compatible client commands and capability preflight govern inbound command behavior; consumer hook argv/job configuration is independent and need not change client JSON results.',
'REQ-BDC-1126':'Forwarded uncached requests use upstream HTTP responses or protocol refusals; the ADR generic hook applies to locally recorded conflicts rather than adding local conflict processing to all forwarded failures.',
'REQ-BDC-1127':'Forwarded writes leave no local commit/outbox entry, so no local queued-write conflict or configured hook is implied by a forwarded failure.',
'REQ-BDC-1128':'Recording a claim conflict explicitly invokes1113 only when configured. Its rationale explicitly says no notification without a configured hook. This preserves consumer neutrality and no out-of-box notification while extending the existing hook to full claim conflicts; the cross-reference means one1113 invocation, not two independent calls.'}
assert set(notes)==set(peers)
source=next(r['source']for r in read('docs/plans/phase-e/record-briefs.json')if r['record_id']==rid)
coverage=[
 {'source_clause':'Recorded conflicts need resolution; different consumers use different messaging systems and reactions.','coverage':'ADR context names this problem and forces; claim conflicts now share the exact conflict definition and therefore this consumer-neutral context.'},
 {'source_clause':'Hook as consumer extension point using the sc-cron/sc-invoke job model.','coverage':'ADR decision first paragraph;1113 supplies execution rules and1128.S3 delegates claim-conflict execution to1113.'},
 {'source_clause':'Consumer names allowed commands; Monty invokes generic run host function using configured argv, never shell.','coverage':'ADR decision explicitly preserves all three constraints; no related record adds a builtin consumer command.'},
 {'source_clause':'Product ships no hook script and names no consumer; first consumer hook stays in external agent tooling.','coverage':'ADR decision second paragraph and boundary-lint rationale.1128 does not introduce a product script, consumer name or fixed recipient.'},
 {'source_clause':'First consumer sends agent message through monty-invoke and may render via sc-compose.','coverage':'ADR decision describes external consumer implementation, not a mandatory product notification or new builtin job.'},
 {'source_clause':'Five rejected alternatives with reasons.','coverage':'Full imported Alternatives Considered retains builtin messaging, shipped notify script, compiled messaging plugins, no notification/polling only, and reusing bd hooks, all with original reasons.'},
 {'source_clause':'Positive consumer freedom/job-model reuse/boundary lint; negative consumer setup and no notification out of box.','coverage':'Both consequences lists retain these effects.1113.S2 and1128 rationale explicitly preserve no configured hook => no invocation/no promised notification.'},
 {'source_clause':'Owner01MAH1V235WCZV9F51J16GJG9E extends shared conflict definition to queued claims refused for existing issues; deleted-issue claim is excluded.','coverage':'Exact shared definition verified in frozen TTL/export, consumed byADR1107andhook-relatedrecords.1123existing-issue branch and1128claim-conflict hook use that category;404deletion does not trigger it.'}]
pair=[]
for p in peers:
 entries=[e for e in d['entries']if e['partner']==p]
 pair.append({'partner':p,'result':'no finding','reason':notes[p],'whole_object_sha256':hashlib.sha256(json.dumps(objects[p],sort_keys=True).encode()).hexdigest(),'attached_definition_count':len(defs[p]),'split_comparisons':len(entries),'maximum_overlap_p':max(e['overlap_p']for e in entries),'maximum_restriction_sum':max(sum(e['relation'][k]for k in ['A restricts B','B restricts A','both'])for e in entries)})
report={'record_id':rid,'complete':True,'comparison_complete':True,'accepted':False,'compared_records':peers,'index':str(W/'index.json'),'index_sha256':sha(W/'index.json'),'definitions':str(W/'definitions.ttl'),'definitions_sha256':sha(W/'definitions.ttl'),'record_count':38,'whole_imported_records_read':True,'attached_definitions_read':True,'definition_export_verified_against_TTL':True,'unique_attached_definition_nodes':154,'attached_definition_bodies_read':323,'definition_read_evidence':str(R/'attached-definitions-read.json'),'dry_run':str(R/'dry-run.json'),'actual_results':str(R/'crosscheck.json'),'actual_pairs':d['pairs'],'requests':d['requests'],'skipped':d['skipped'],'model':d['model'],'probability_leads':[],'probability_policy':'All37peers manually reviewed regardless of probability. Probabilities are reading leads, never finding classifications or acceptance thresholds.','findings':[],'pair_readings':pair,'source':source,'source_coverage':coverage,'definition_ruling':str(W/'definition-ruling.json'),'rawpaths':{'index':str(W/'index.json'),'definitions':str(W/'definitions.ttl'),'export':str(W/'definitions-by-record.json'),'dry':str(R/'dry-run.json'),'actual':str(R/'crosscheck.json'),'attached_definitions':str(R/'attached-definitions-read.json')},'quality_rejudged':False,'record_edits':0,'shared_graph_edits':0,'summary':'No conflict, unclear overlap or source gap. Full claim conflicts reuse the configured consumer-neutral hook; no builtin notification and no unconditional delivery-to-agent promise.'}
(R/'cross-record-review.json').write_text(json.dumps(report,indent=2)+'\n');print('Complete37peerreview/93livecomparisons; findings[]; manifestSHA',sha(R/'cross-record-review.json'))
