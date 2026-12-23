import json, hashlib
from pathlib import Path
from rdflib import Graph, Namespace, URIRef, Literal, RDF
root=Path.cwd(); w=Path('.sc/judge-jev/author/NFR-BDC-1102/rewrite-branch-scopes')
b=json.loads((w/'input.json').read_text()); rid=b['record_id']; f=Path(b['file']); assert not f.exists()
template=Path(b['template_draft']).read_text(); assert '## '+rid+':' in template
for k in ['title','status','version','created','last_updated','owner']: assert b['vars'][k] in template
concern={'record_id':rid,'source':b['source'],'concern':b['concern'],'statement_limit':2,'duties':[{'source_clause':1,'duty':'Preserve every acknowledged cached write with its outbox delivery state through a crash and restart.','single_obligation':'One durable output invariant over the write and its accompanying entry/state.'},{'source_clause':2,'duty':'Resume each outbox entry under REQ-BDC-1109 delivery rules for the preserved state.','single_obligation':'One recovery-policy duty; pending/refused/conflict cases are the existing rule inputs.'}],'same_concern':True,'within_limit':True,'omitted_source_obligations':[]}
(w/'concern-check.json').write_text(json.dumps(concern,indent=2)+'\n')
text=template.replace('### Requirement Statement','''### Requirement Statement

**MUST statements:**

- After a daemon crash and restart, the local store MUST contain every acknowledged cached write with its outbox entry in its preserved state.
- After restart, the daemon MUST process each outbox entry under REQ-BDC-1109's delivery rules for its preserved state.''')
text=text.replace('### Rationale','''### Rationale

Cached writes are acknowledged independently of bd connectivity. Recovery keeps the acknowledged local change and its existing delivery state, rather than treating every retained entry as a new pending delivery. REQ-BDC-1109 governs resumed delivery; forwarded writes are outside this local durability guarantee.''')
text=text.replace('### Success Criteria','''### Success Criteria

**Acceptance Criteria:**

- [ ] After a controlled crash and restart, each acknowledged cached write remains in the local store and its outbox entry retains its pre-crash state.
- [ ] Restarted delivery sends pending entries only when REQ-BDC-1109 permits them.
- [ ] Restarted delivery never sends retained refused or conflict entries again.
''')
f.write_text(text.rstrip()+'\n')
jj=Namespace('urn:judge-jev:ontology#'); repo=Namespace('urn:raptor:repo:beads-cache#'); own=Graph(); providers=Graph()
active=Graph().parse(json.loads(Path('.sc/judge-jev/review/final-freeze.json').read_text())['definitions'])
new=Graph().parse('.sc/judge-jev/author/REQ-BDC-1108/rewrite-branch-scopes/definitions.ttl')
new+=Graph().parse('.sc/judge-jev/author/NFR-BDC-1101/rewrite-branch-scopes/definitions.ttl')
allg=active+new
ids=['urn:judge-jev:definition:phase-e/shared/3','urn:judge-jev:definition:phase-e/shared/6','urn:judge-jev:definition:phase-e/shared/8','urn:judge-jev:definition:phase-e/shared/1','urn:judge-jev:definition:phase-e/NFR-BDC-1102/crash-state-2','urn:judge-jev:definition:phase-e/NFR-BDC-1102/crash-state-3','urn:judge-jev:definition:beads-cache/REQ-BDC-1108/branch-scopes/admitted-cached-write','urn:judge-jev:definition:beads-cache/NFR-BDC-1101/branch-scopes/1']
for i,iri in enumerate(ids):
 d=URIRef(iri); assert (d,RDF.type,jj.Definition) in allg
 for pred in [RDF.type,jj['term'],jj.text,jj.source]:
  for obj in allg.objects(d,pred): providers.add((d,pred,obj))
 a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes/provider/{i}')
 own.add((a,RDF.type,jj.Attachment));own.add((a,jj.record,repo[rid]));own.add((a,jj.definition,d))
d=URIRef(f'urn:judge-jev:definition:beads-cache/{rid}/branch-scopes/acknowledged-cached-write')
a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes/own/acknowledged-cached-write')
for triple in [(d,RDF.type,jj.Definition),(d,jj['term'],Literal('acknowledged cached write')),(d,jj.text,Literal('An admitted cached /v0 write for which a client has received an acknowledgement.')),(d,jj.source,Literal('docs/plans/phase-e/record-briefs.json')),(d,jj.attachedTo,a),(a,RDF.type,jj.Attachment),(a,jj.record,repo[rid])]:own.add(triple)
own.bind('jj',jj); providers.bind('jj',jj)
own.serialize(w/'definitions.ttl',format='turtle'); providers.serialize(w/'providers.ttl',format='turtle')
(w/'source-check.json').write_text(json.dumps({'source_commit':'3e49dbc','vars_match_template':True,'source_obligations_preserved':True,'new_term_source':'record-briefs.json NFR-BDC-1102 clause1; supplied cached-write admission source in REQ-BDC-1108','initial_sha256':hashlib.sha256(f.read_bytes()).hexdigest()},indent=2)+'\n')
