import json
from pathlib import Path
from rdflib import Graph, Namespace, RDF, Literal, URIRef

root=Path.cwd();w=Path('.sc/judge-jev/author/REQ-BDC-1124/rewrite-branch-scopes')
b=json.loads((w/'input.json').read_text());rid=b['record_id'];f=Path(b['file'])
assert not f.exists(), 'Fresh target must remain absent until copying supplied scaffold'
draft=Path(b['template_draft']).read_text()
for k,v in b['vars'].items():
 if k=='id': assert f'## {v}:' in draft
 elif k in ['title','status','version','created','last_updated','owner']: assert str(v) in draft
statements=[
 'The cache MUST register a scope with a `<db>@<branch>/<custom>` name and a set of bd queries.',
 'A CLI command MUST remove a registered scope.',
 'After a scope is removed, the cache MUST drop each bead it held once that bead has no pending outbox entry and no open conflict, unless another registered scope holds it.',
]
assert len(statements)<=b['statement_limit']
text=draft.replace('### Requirement Statement\n','### Requirement Statement\n\n**MUST statements:**\n\n'+'\n'.join('- '+s for s in statements)+'\n\n')
text=text.replace('### Rationale\n',"### Rationale\n\nA registered scope names its database, branch and query set. Removing the registration releases its beads only after their work is complete and no other registered scope holds them.\n\n")
text=text.rstrip()+'''\n\n**Acceptance Criteria:**

- [ ] Register a scope and inspect its database/branch/custom name and its set of bd queries.
- [ ] Remove a registered scope through a CLI command and inspect that the registration is absent.
- [ ] After removal, a bead held by no other registered scope is dropped once it has neither a pending outbox entry nor an open conflict.
- [ ] A bead remains stored while another registered scope holds it or while it has pending work or an open conflict.
'''
f.write_text(text)
(w/'concern-check.json').write_text(json.dumps({'record_id':rid,'concern':b['concern'],'statement_limit':3,'checks':[{'statement':1,'duty':'Register a scope carrying its composite name and query set','source_clause':1,'same_concern':True},{'statement':2,'duty':'Remove scope registration through CLI','source_clause':2,'same_concern':True},{'statement':3,'duty':'Drop a removed scope\'s unshared beads after pending/conflict conditions clear','source_clause':3,'same_concern':True}],'render_count':1,'source':b['source'],'pending_anchor_status':'ANC-022..025 proposed; owner words authorize this draft, not represented as locked'},indent=2)+'\n')

jj=Namespace('urn:judge-jev:ontology#');g=Graph().parse('.sc/judge-jev/definitions.ttl')
byterm={str(g.value(d,jj['term'])):d for d in g.subjects(RDF.type,jj.Definition)}
terms=['scope','bead','cache','pending outbox entry','open conflict','outbox entry','conflict','Dolt database','bd','bd/Dolt server']
providers=Graph();own=Graph();providers.bind('jj',jj);own.bind('jj',jj)
lookups=[]
for i,term in enumerate(terms):
 d=byterm[term]
 for p,o in g.predicate_objects(d):
  if p!=jj.attachedTo: providers.add((d,p,o))
 a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes/provider/{i}')
 own.add((a,RDF.type,jj.Attachment));own.add((a,jj.record,URIRef('urn:raptor:repo:beads-cache#'+rid)));own.add((a,jj.definition,d))
 lookups.append({'term':term,'iri':str(d),'text':str(g.value(d,jj.text)),'source':str(g.value(d,jj.source))})
new=[
 ('registered-scope','registered scope','A named set of bd queries for one Dolt database and Dolt branch, registered with the cache.'),
 ('dolt-branch','Dolt branch','A branch of a Dolt database, rather than a Git branch.'),
 ('name-format','<db>@<branch>/<custom>','A scope name whose db is the Dolt database name, branch is the Dolt branch name and custom is the custom scope name.'),
 ('bd-queries','bd queries','The queries associated with a scope to select its beads.'),
]
for name,term,text in new:
 d=URIRef('urn:judge-jev:definition:beads-cache/branch-scopes/'+name)
 a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes/own/'+name)
 own.add((d,RDF.type,jj.Definition));own.add((d,jj['term'],Literal(term)));own.add((d,jj.text,Literal(text)));own.add((d,jj.source,Literal('docs/plans/phase-e/record-briefs.json')))
 own.add((a,RDF.type,jj.Attachment));own.add((a,jj.record,URIRef('urn:raptor:repo:beads-cache#'+rid)));own.add((a,jj.definition,d))
providers.serialize(w/'providers.ttl',format='turtle');own.serialize(w/'definitions.ttl',format='turtle')
(w/'definition-lookups.json').write_text(json.dumps({'reused':lookups,'new':[{'term':term,'text':text,'source':'record-briefs.json source clause1; ANC-022/024 owner quotes (proposed anchors)'} for _,term,text in new]},indent=2)+'\n')
print(f)
