# /// script
# dependencies = ["rdflib"]
# ///
import json,hashlib
from pathlib import Path
from rdflib import Graph,Namespace,RDF
W=Path('.sc/judge-jev/review/branch-scopes');R=W/'REQ-BDC-1120';p=R/'cross-record-review.json';old=json.loads(p.read_text());archive=R/'cross-record-review-v2.json';assert not archive.exists();archive.write_bytes(p.read_bytes())
x2=json.loads((W/'index-v2.json').read_text());x3=json.loads((W/'index-v3.json').read_text());r2={r['id']:r for r in x2['requirements']+x2['decisions']};r3={r['id']:r for r in x3['requirements']+x3['decisions']};e2=json.loads((W/'definitions-by-record-v2.json').read_text())['by_record'];e3=json.loads((W/'definitions-by-record-v3.json').read_text())['by_record'];delta=sorted(r for r in r3 if r2[r]!=r3[r] or e2[r]!=e3[r]);assert delta==['REQ-BDC-1106','REQ-BDC-1125']
J=Namespace('urn:judge-jev:ontology#');g=Graph().parse(W/'definitions-v3.ttl');resolved={r:set() for r in r3}
for a in g.subjects(RDF.type,J.Attachment):
 r=str(g.value(a,J.record)).rsplit('#',1)[-1]
 if r not in resolved:continue
 for d in set(g.subjects(J.attachedTo,a))|set(g.objects(a,J.definition)):resolved[r].add((str(g.value(d,J['term'])),str(g.value(d,J.text))))
assert all(sorted(resolved[r])==[tuple(v) for v in e3[r]] for r in r3)
a=json.loads((R/'delta-v3-actual.json').read_text());assert a['success'];data=a['data'];assert sorted(set(v['partner'] for v in data['entries']))==delta;assert not data['skipped']
for en in data['entries']:
 restrict=sum(en['relation'].get(k,0) for k in ['A restricts B','B restricts A','both'])
 print(en['partner'],en['statement_index'],'overlap',en['overlap_p'],'restriction',restrict)
notes={'REQ-BDC-1106':'The28 cached capability tokens describe cached operations and implemented argument behaviours; only cached requests trigger1120file lifecycle. HTTP-reachable forwarded-token union does not convert forwarded requests into cached requests, and unsupported cached behaviour tokens stay excluded. Context itself is a cached operation even though it has no capability token, so requesting context may legitimately open/reset/reopen the mount file.', 'REQ-BDC-1125':'Client argument preflight may GET target context before rejecting an unsupported command. That context GET is a cached request and can legitimately drive1120file lifecycle; refusing the unsupported operation request does not require absence of context-file activity. Supported commands choose their mount via selected Dolt branch. Direct bd-host client operation imposes no file duty on the thin client.'}
for row in old['pair_readings']:
 if row['peer'] in notes:row['reason']=notes[row['peer']];row['review_version']='v3delta';row['raw_evidence']=str(R/'delta-v3-actual.json')
 else:row['review_version']='v2preserved';row['equality_verified_to_v3']=True
h=lambda q:hashlib.sha256(q.read_bytes()).hexdigest();old['index']=str(W/'index-v3.json');old['index_sha256']=h(W/'index-v3.json');old['definitions']=str(W/'definitions-v3.ttl');old['definitions_sha256']=h(W/'definitions-v3.ttl')
old['review_lineage']={'base_manifest':str(archive),'base_index_sha256':h(W/'index-v2.json'),'base_definitions_sha256':h(W/'definitions-v2.ttl'),'delta_records':delta,'unchanged_record_objects_and_term_contexts':sorted(set(r3)-set(delta)),'unchanged_count':35,'candidate_record_and_context_equal':True,'verification':'Compared every full Raptor object and its sorted attached term/text pairs across V2/V3; only1106/1125differ. ParsedTTL independently and verified V3term export for all37records.','owner_sources':['3ee2a69','454b920'],'delta_dry_run':str(R/'delta-v3-dry-run.json'),'delta_actual':str(R/'delta-v3-actual.json'),'delta_pairs':data['pairs'],'delta_requests':data['requests'],'delta_skipped':data['skipped']}
old['definitions_read']={'unique_term_bodies':len(set(v for rows in resolved.values() for v in rows)),'attached_term_bodies':sum(map(len,resolved.values())),'attachment_export_verified_against_ttl':True,'export':str(W/'definitions-by-record-v3.json'),'reading_lineage':'All V2wholeobjects/terms read; two changed V3wholeobjects and every attached term body read;35unchanged objects/contexts verified equal.'}
old['raw_evidence_paths'] +=[str(archive),str(R/'delta-v3-dry-run.json'),str(R/'delta-v3-actual.json'),str(R/'delta-v3-actual.stderr'),str(W/'definitions-by-record-v3.json'),str(W/'v2-v3-delta.json')];old['complete']=True;old['record_access']='Whole37V2Raptorobjects and all attachedterms read;V3wholechanged1106/1125objects/terms manually read;all35remainingfullobjects/contexts verified equal; no rawMarkdown reviewed.'
p.write_text(json.dumps(old,indent=2)+'\n');print('V3manifest saved: full36scope from84V2pairs +',data['pairs'],'V3delta pairs; no new findings')
