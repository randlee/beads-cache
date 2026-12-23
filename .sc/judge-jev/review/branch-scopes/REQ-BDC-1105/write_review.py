import json,hashlib
from pathlib import Path
p=Path('.sc/judge-jev/review/branch-scopes');w=p/'REQ-BDC-1105'
f=json.load(open(p/'freeze.json'));x=json.load(open(p/'index.json'));raw=json.load(open(w/'crosscheck.json'));dry=json.load(open(w/'dry-run.json'))
records={r['id']:r for r in x['requirements']+x['decisions']};candidate='REQ-BDC-1105';peers=sorted(set(records)-{candidate})
assert len(peers)==36 and raw['success'] and dry['success'];assert set(e['partner'] for e in raw['data']['entries'])==set(peers)
for k in ['index','definitions']:assert hashlib.sha256(Path(f[k]).read_bytes()).hexdigest()==f[k+'_sha256']
notes={
'NFR-BDC-1101':'Branch selection determines which local rows answer a cached request; it does not require contacting bd or change cached responsiveness.',
'NFR-BDC-1102':'Durability preserves cached writes and outbox state for the addressed branch; mount isolation neither deletes those data nor changes delivery state.',
'NFR-BDC-1103':'Mount/project routing can be driven by controlled inputs; this deployment requirement mandates no timing-dependent test mechanism.',
'REQ-BDC-1101':'Domain mount routing does not replace the sc-runtime-owned daemon, configuration, logging, transport or storage platform.',
'REQ-BDC-1102':'Branch mount prefixes do not change pinned bd wire types, schema or fixture provenance.',
'REQ-BDC-1103':'Branch isolation is an access constraint, whereas the peer constrains schema names/materialized state; no storage mechanism is prescribed by1105.',
'REQ-BDC-1104':'Each mount hosts the same pinned /v0 protocol; the new branch prefix does not replace or weaken handshake or stock-bd acceptance.',
'REQ-BDC-1106':'Advertising project.enforce matches1105 project checks. Context is an exempt local discovery endpoint; operation capability contents are separate.',
'REQ-BDC-1107':'The CLI command surface and stock-bd interoperability can target the same default or explicit branch mount;1105 does not restrict command groups.',
'REQ-BDC-1108':'Cached writes are admitted only after the project check, so a mismatched project is outside cached-write local commit/outbox guarantees.',
'REQ-BDC-1109':'Delivery order/retry concerns outbox entries; selected branch routing imposes no contradictory order or resend rule.',
'REQ-BDC-1110':'ID minting/accepted-ID stability are independent of URL routing. Branch selection does not require remapping an issue ID.',
'REQ-BDC-1111':'Registered scope queries explicitly operate on the scope Dolt branch; retained membership does not permit serving another branch through a mount.',
'REQ-BDC-1112':'Conflict rows/version retention coexist with branch-specific access; no record requires cross-branch data exposure.',
'REQ-BDC-1113':'Hook execution/input/failure isolation does not dictate mount count or require operating another branch. Required inputs do not prohibit branch context.',
'REQ-BDC-1114':'Ready/blocked are computed from the addressed branch issue/dependency rows; no stored readiness state is introduced by routing.',
'REQ-BDC-1115':'The method inventory and async/sync feature boundary do not prohibit a branch-aware project argument or branch addressing.',
'REQ-BDC-1116':'A default CLI backend may operate on the addressed branch; serving branch views does not require using HTTP as the default outbound transport.',
'REQ-BDC-1117':'Serving an emulated bd project through the cache daemon is not starting or supervising a bd serve child. Project views and process supervision are distinct.',
'REQ-BDC-1118':'A thin Python HTTP client can address a branch mount without implementing cache/store/sync logic.',
'REQ-BDC-1119':'Typed administration/MCP registration governs tool generation, not which Dolt branch a project mount exposes.',
'REQ-BDC-1120':'1120 governs one SQLite file and handle lifecycle per database;1105 governs branch data access.1105 does not require one file per branch or prescribe a physical storage layout.',
'REQ-BDC-1121':'Admitted cached-write after-edges and atomicity apply after1105 project validation; the branch routing rule imposes no contrary edge creation duty.',
'REQ-BDC-1122':'Guarded revision chaining after conflict resolution does not override branch selection or project validation.',
'REQ-BDC-1123':'Admitted offline claims explicitly include1105 project validation; a wrong-project request is not entitled to offline success.',
'REQ-BDC-1124':'The db@branch/custom scope identity and removal/retention lifecycle use the same database/branch address space; namespace and lifecycle duties are complementary.',
'REQ-BDC-1125':'The client must use its selected Dolt branch;1105 provides the explicit branch root and the default alias. Nondefault branch selection does not change what the default alias means.',
'REQ-BDC-1126':'Unresolved offline error precedence: offered uncached request is defined solely by operation membership, so a wrong-project uncached request while bd is unreachable is assigned incompatible problem codes by1105.s3 and1126.s2.',
'REQ-BDC-1127':'Not committing/queueing forwarded writes does not prevent project checks or correct branch targeting; validation is not applying the forwarded write locally.',
'ADR-BDC-1101':'Fresh framework scaffolding and absence of legacy design inheritance do not dictate or forbid the new project mount mapping.',
'ADR-BDC-1102':'The database-only /db/<name> mount remains as the default branch alias, while /db/<db>@<branch> adds branch views. The ADR does not state only database-only mounts are allowed; one daemon remains.',
'ADR-BDC-1103':'Cached local/outbox persistence and forwarded execution are separate paths under the addressed branch; the architectural distinction does not remove project enforcement.',
'ADR-BDC-1104':'The Dolt-shaped conflict model and local-version serving operate within a selected branch; neither requires branch mixing.',
'ADR-BDC-1105':'Outbound CLI-default/remote-HTTP selection and no child-server supervision coexist with one frontend process hosting many project mounts.',
'ADR-BDC-1106':'Separate shared backend crates and async default do not prohibit branch-aware project addressing or force HTTP dependencies onto a CLI-only consumer.',
'ADR-BDC-1107':'Consumer-neutral configured hooks do not alter project routing, loopback binding or the one-process deployment model.',
}
assert set(notes)==set(peers)
finding={'id':'BRANCH-1105-1126-001','kind':'conflict','records':['REQ-BDC-1105','REQ-BDC-1126'],'shared_concern':'Problem response for an uncached request with a mismatched project header while bd is unreachable','candidate_clause':records[candidate]['requirement_statement']['statements'][2]['text'],'peer_clause':records['REQ-BDC-1126']['requirement_statement']['statements'][1]['text'],'condition':'GET /db/p@branch/v0/beads/issues:query?q=status=open, a present wrong Bd-Project-Id, and bd unreachable. issues.query is an offered uncached operation under the attached definitions.','evidence':['docs/plans/phase-e/record-briefs.json:1105/1126','Attached offered uncached /v0 request definition has no project-validation qualifier.'],'status':'unresolved','resolution':'Await architect/owner precedence ruling or source correction. Smallest proposal: project validation precedes forwarding/offline503, explicitly qualifying1126 to requests that pass the daemon project check.'}
review={'record_id':candidate,'complete':False,'comparison_complete':True,'accepted':False,'acceptance_eligible':False,'compared_records':peers,'index':f['index'],'index_sha256':f['index_sha256'],'definitions':f['definitions'],'definitions_sha256':f['definitions_sha256'],'dry_run':str(w/'dry-run.json'),'actual_results':str(w/'crosscheck.json'),'actual_pairs':raw['data']['pairs'],'requests':raw['data']['requests'],'skipped':raw['data']['skipped'],'model':raw['data']['model'],'whole_imported_records_read':True,'attached_definitions_read':True,'findings':[finding],'pair_readings':[{'partner':rid,'result':'unresolved conflict' if rid=='REQ-BDC-1126' else 'no finding','reason':notes[rid]} for rid in peers],'source_coverage':[{'statement':1,'source':'Each database/branch has one project at its branch URI, plus database-only alias for the default branch.','coverage':'Statement1 and attached branch mount roots definition.'},{'statement':2,'source':'Each request reads/writes only its addressed Dolt branch.','coverage':'Statement2 branch access confinement.'},{'statement':3,'source':'Present mismatched project is refused with invalid_argument/project_mismatch; absent header and healthz/context exempt.','coverage':'Statement3 conditions, refusal content and acceptance criteria; cross-record offline-error precedence with1126 remains unresolved.'},{'statement':4,'source':'One daemon process and one loopback port for all databases and branches.','coverage':'Statement4.'}],'governing_sources':['ANC-006 v1 locked','ANC-016 v2 locked','ANC-025 v2 locked','docs/plans/phase-e/record-briefs.json'],'edits_after_quality':0,'quality_rejudged':False}
(w/'cross-record-review.json').write_text(json.dumps(review,indent=2)+'\n')
print('Saved review:36whole peers,83actualcomparisons;oneunresolvedsourceprecedencepoint')
