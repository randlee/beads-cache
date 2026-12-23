import json,hashlib
from pathlib import Path
W=Path('.sc/judge-jev/review/branch-scopes');R=W/'ADR-BDC-1105';rid='ADR-BDC-1105'
x=json.load(open(W/'index-v2.json'));objs={r['id']:r for r in x['requirements']+x['decisions']};raw=json.load(open(R/'crosscheck.json'));d=raw['data'];peers=sorted(set(objs)-{rid});assert raw['success'] and set(e['partner'] for e in d['entries'])==set(peers) and not d['skipped']
reasons={
'ADR-BDC-1101':'Regeneration and framework provenance do not change the outbound bd transport choice; runtime framework transport ownership is distinct from domain bd adapters.',
'ADR-BDC-1102':'The cache serves bd-compatible inbound mounts, while ADR1105 chooses its outbound bd transport; emulating bd serve projects does not start or supervise bd serve processes.',
'ADR-BDC-1103':'Cached operations complete locally, so cached callers avoid CLI latency; forwarded operations are a separate HTTP-only bd-owned path and may wait on bd.',
'ADR-BDC-1104':'The base/ours/theirs model and absent base for creates are independent of whether backend delivery uses CLI or HTTP.',
'ADR-BDC-1106':'Separate sc-beads/sc-bd-cli/sc-bd-http crates and shared tests refine the transport design; consumer-specific dependency selection remains possible. The shared contract suite ownership is clear.',
'ADR-BDC-1107':'Monty remains a configured hook/job extension point. Declining monty-invoke for ordinary bd calls does not prohibit Monty scripts reacting to conflicts through configured host commands.',
'NFR-BDC-1101':'Its no-wait rule applies only to cached read/write operations, exactly matching the newly scoped cached-caller consequence; forwarded operations are excluded.',
'NFR-BDC-1102':'Durability preserves acknowledged cached writes and outbox delivery state; outbound transport selection does not remove that local guarantee or apply it to forwarded writes.',
'NFR-BDC-1103':'CLI and HTTP adapters and contract suite tests can use controlled inputs; transport architecture does not require real-time process or network timing in tests.',
'REQ-BDC-1101':'Framework runtime transport comes from sc-runtime; the bd-domain adapters selected by ADR1105 do not replace that framework transport service.',
'REQ-BDC-1102':'Both transports share the pinned bd1.4.2 schema/wire/fixture basis; the ADR does not select another protocol release.',
'REQ-BDC-1103':'Dolt-shaped SQLite tables and exclusions for materialized blocking state/legacy migration impose no conflicting transport selection.',
'REQ-BDC-1104':'The daemon inbound /v0 and stock bd connect acceptance remain, regardless of its upstream CLI or HTTP adapter. Serving that contract is distinct from supervising bd serve.',
'REQ-BDC-1105':'Branch mount isolation and one loopback daemon remain independent of upstream transport; a bd serve project view is not a supervised bd serve process.',
'REQ-BDC-1106':'Cached token advertisement and online upstream capability discovery do not prescribe an HTTP forwarding capability for the CLI adapter; 1126 controls invocation availability.',
'REQ-BDC-1107':'Unresolved scope question: unconditional execute-every-client-command wording versus CLI-only uncached requests receiving503. The exposed client set contains uncached label/search/comment-list commands.',
'REQ-BDC-1108':'Admitted cached writes commit and answer locally with atomic outbox insertion, which is why callers avoid CLI latency; forwarding is outside those duties.',
'REQ-BDC-1109':'The pusher can use the selected backend while retaining delivery ordering, unavailable retry and refusal nonresend behavior; no contrary transport-specific retry is added.',
'REQ-BDC-1110':'Local ID minting, create collision conflicts and accepted ID stability are unaffected by CLI-first/remote-HTTP transport selection.',
'REQ-BDC-1111':'Registered-scope pulling and protected row retention are independent of transport; configured backend can supply the rows, while response-locality belongs to cached operations.',
'REQ-BDC-1112':'Stored conflicts and resolution choices are local behavior and coexist with either outbound adapter; no forwarded write is made into a local guarded write.',
'REQ-BDC-1113':'Monty conflict hooks remain allowed and isolated from delivery; ADR rejects invoking bd through monty-invoke as its backend transport, not configured conflict jobs.',
'REQ-BDC-1114':'Ready/blocked computation from local issues/dependencies does not require contacting the selected backend for each request.',
'REQ-BDC-1115':'Both adapters implement the shared async-default trait with optional sync variant; CLI MVP versus remote HTTP does not change its method inventory.',
'REQ-BDC-1116':'CLI --json implementation and selection when no remote URL is configured are the concrete refinement of the ADR MVP/default decision.',
'REQ-BDC-1117':'Remote configured HTTP and never starting/supervising bd serve directly refine the ADR. High overlap on1117.S3 is architectural decision versus its implementation requirement with clear ownership, not conflicting duplication.',
'REQ-BDC-1118':'Python is an inbound HTTP client of the daemon; ADR selects the daemon outbound adapter to bd. Python therefore can remain HTTP-only while the daemon uses CLI to bd.',
'REQ-BDC-1119':'Generated administrative MCP tools do not prescribe or supervise the outbound bd transport.',
'REQ-BDC-1120':'Per-mount files open/idle-close/reopen only for cached requests; forwarded operations can use bd HTTP without opening or keeping local files active.',
'REQ-BDC-1121':'The redefined /v0 write is admitted cached-only, so its atomic after-edges are not imposed on forwarded operations and are independent of CLI/HTTP choice.',
'REQ-BDC-1122':'Resolved-entry state and guarded revision rebasing govern local outbox delivery, not upstream adapter selection or forwarding.',
'REQ-BDC-1123':'Offline admitted claims remain successful from the store and later refusal resolves/replaces-or-deletes under retention guards; claim is cached and no forwarding is required.',
'REQ-BDC-1124':'Named db@branch scope registration/removal and safe cleanup can use either backend and do not change forwarding availability.',
'REQ-BDC-1125':'bdc sends HTTP messages to its configured daemon or bd host; this is client-to-server traffic, distinct from the daemon-to-bd CLI MVP adapter. Output compatibility and request set remain separate from backend availability.',
'REQ-BDC-1126':'The corrected v4 explicitly forwards offered uncached requests only under reachable sc-bd-http, returns503 under CLI/unreachable bd, and checks validation first; undefined operations get404. This resolves the earlier reachable-CLI mismatch.',
'REQ-BDC-1127':'A forwarded write is an uncached write actually sent under1126, so it exists only on the HTTP path and leaves neither local write nor outbox entry, consistent with the ADR.'}
assert set(reasons)==set(peers)
findings=[{'id':'ADR1105-1107-CLI-availability','kind':'conflict','records':[rid,'REQ-BDC-1107'],'shared_concern':'Availability of every advertised client command under the CLI-only MVP transport','condition':'A valid stock bd labels add command against a daemon mount using a working sc-bd-cli backend; label addition is in1125 command set but not cached operation set.','source':['ADR1105 source ac1d460','REQ1126 source a642561','REQ1107 S4 and acceptance criterion4 in final imported object'],'candidate_clause':objs[rid]['consequences']['negative'][1],'peer_clause':objs['REQ-BDC-1107']['requirement_statement']['statements'][3]['text'],'status':'unresolved','resolution':'Parent/architect triage requested: is execute-every-command interoperability about the command/wire surface, allowing unavailable results under a CLI-only backend, or conditional on HTTP forwarding availability? No record edited and no interpretation silently assumed.'}]
coverage=[
 {'source':'CLI is MVP transport, HTTP configured remote and only forwarder; daemon never supervises bd serve','coverage':'Decision all three sentences; concrete refinements1116/1117/1126.'},
 {'source':'CLI works without server, forwarding requires bd HTTP messages, remote server absent in some MVP deployments','coverage':'Context and rationale name these forces and the transport problem.'},
 {'source':'Reject supervising local bd serve, HTTP-only MVP, bd through monty-invoke','coverage':'Three named Alternatives Considered with all source rejection reasons.'},
 {'source':'MVP no server; configured HTTP forwarding shares one contract suite','coverage':'Both positive consequences and final negative shared-suite cost.'},
 {'source':'CLI process cost hidden only from cached callers; forwarded callers wait; CLI uncached unavailable','coverage':'Negative consequences first two bullets;1126HTTP-only/CLI503 refinement,1107availability scope awaiting interpretation.'}]
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
report={'record_id':rid,'complete':False,'comparison_complete':True,'accepted':False,'compared_records':peers,'index':str(W/'index-v2.json'),'index_sha256':sha(W/'index-v2.json'),'definitions':str(W/'definitions-v2.ttl'),'definitions_sha256':sha(W/'definitions-v2.ttl'),'dry_run':str(R/'dry-run.json'),'actual_results':str(R/'crosscheck.json'),'actual_pairs':d['pairs'],'requests':d['requests'],'skipped':d['skipped'],'model':d['model'],'whole_imported_records_read':True,'attached_definitions_read':True,'unique_attached_definition_nodes':149,'definition_export_verified_against_TTL':True,'definition_read_evidence':str(R/'attached-definitions-read.json'),'findings':findings,'pair_readings':[{'partner':p,'result':'unresolved scope question' if p=='REQ-BDC-1107' else 'no finding','reason':reasons[p]}for p in peers],'source_coverage':coverage,'quality_rejudged':False,'record_edits':0}
(R/'cross-record-review.json').write_text(json.dumps(report,indent=2)+'\n');print('Saved fullscope review; one scope clarification pending')
