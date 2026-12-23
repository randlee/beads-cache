# /// script
# dependencies = ["rdflib"]
# ///
import json
from pathlib import Path
from rdflib import Graph, Namespace, RDF, URIRef, Literal
w=Path('.sc/judge-jev/author/REQ-BDC-1105/rewrite-branch-scopes')
b=json.loads((w/'input.json').read_text());f=Path(b['file']);assert not f.exists()
s=(w/'template-draft.md').read_text()
s=s.replace('### Requirement Statement\n','''### Requirement Statement

**MUST statements:**

- Each Dolt branch of each Dolt database MUST be served as one bd serve project at its branch mount roots.
- Each request MUST be confined to the Dolt branch named by its mount root.
- Except for healthz and context, the daemon MUST refuse a request whose present Bd-Project-Id names a different project with bd's problem body containing code invalid_argument and reason project_mismatch.
- Exactly one daemon process MUST serve every database and branch of one bd/Dolt server through one loopback port.
''')
s=s.replace('### Rationale\n','''### Rationale

Separate branch mounts let users of one database work on different Dolt branches. The default branch also has the database-only mount alias. Project-header checking protects the project addressed by a request, while one daemon serves the server's databases and branches.
''')
s=s.replace('### Success Criteria','''### Success Criteria

**Acceptance Criteria:**

- [ ] For each database and branch, /db/<db>@<branch> serves its project; /db/<db> serves that database's default branch project.
- [ ] Requests through two branch mounts of one database access only their respective branches.
- [ ] A present mismatched Bd-Project-Id on a non-exempt request receives code invalid_argument and reason project_mismatch; an absent header, healthz and context bypass this check.
- [ ] One daemon process on one loopback port serves all databases and branches of one bd/Dolt server.''')
f.write_text(s.rstrip()+'\n')
(w/'concern-check.json').write_text(json.dumps({'concern':b['concern'],'limit':4,'statements':[{'n':1,'duty':'Serve one project using its branch-specific mount mapping, including default alias.','same_concern':True},{'n':2,'duty':'Confine request access to its addressed branch.','same_concern':True},{'n':3,'duty':'Enforce the addressed project check with specified exemptions and refusal body.','same_concern':True},{'n':4,'duty':'Serve the database/branch mount set through one daemon process and port.','same_concern':True}]},indent=2)+'\n')
j=Namespace('urn:judge-jev:ontology#');g=Graph().parse(json.loads(Path('.sc/judge-jev/review/final-freeze.json').read_text())['definitions'])
terms=['Dolt database','bd serve','mount root','project','Bd-Project-Id','bd/Dolt server','daemon','healthz','context',"bd's problem body",'invalid_argument','project_mismatch']
provider=Graph();own=Graph();own.bind('jj',j);provider.bind('jj',j)
for n,t in enumerate(terms):
 ds=[d for d in g.subjects(RDF.type,j.Definition) if str(g.value(d,j['term']))==t];assert len(ds)==1,(t,ds)
 d=ds[0]
 for p,o in g.predicate_objects(d):
  if p!=j.attachedTo: provider.add((d,p,o))
 a=URIRef('urn:judge-jev:attachment:beads-cache/REQ-BDC-1105/branch-scopes/provider/'+str(n))
 own.add((a,RDF.type,j.Attachment));own.add((a,j.record,URIRef('urn:raptor:repo:beads-cache#REQ-BDC-1105')));own.add((a,j.definition,d))
new=[('Dolt branch','A named branch of a Dolt database, selected by its mount root.'),('branch mount roots','The mount /db/<db>@<branch>, where db names the Dolt database and branch names its Dolt branch; the database\'s default branch also has the mount /db/<db>.')]
for n,(t,text) in enumerate(new):
 d=URIRef('urn:judge-jev:definition:beads-cache/REQ-BDC-1105/branch-scopes/'+str(n));a=URIRef('urn:judge-jev:attachment:beads-cache/REQ-BDC-1105/branch-scopes/own/'+str(n))
 for triple in [(d,RDF.type,j.Definition),(d,j['term'],Literal(t)),(d,j.text,Literal(text)),(d,j.source,Literal('docs/plans/phase-e/record-briefs.json')),(d,j.attachedTo,a),(a,RDF.type,j.Attachment),(a,j.record,URIRef('urn:raptor:repo:beads-cache#REQ-BDC-1105'))]:own.add(triple)
own.serialize(w/'definitions.ttl',format='turtle');provider.serialize(w/'providers.ttl',format='turtle')
