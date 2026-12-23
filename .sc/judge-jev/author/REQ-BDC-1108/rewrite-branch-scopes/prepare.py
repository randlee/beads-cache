# /// script
# dependencies = ["rdflib"]
# ///
import json
from pathlib import Path
from rdflib import Graph,Namespace,RDF,URIRef,Literal
w=Path('.sc/judge-jev/author/REQ-BDC-1108/rewrite-branch-scopes');b=json.loads((w/'input.json').read_text());f=Path(b['file']);assert not f.exists()
s=(w/'template-draft.md').read_text()
assert '## REQ-BDC-1108:' in s
s=s.replace('### Requirement Statement\n','''### Requirement Statement

**MUST statements:**

- Every admitted cached /v0 write MUST be committed to the local store.
- The daemon MUST answer an admitted cached /v0 write without contacting bd.
- An admitted cached /v0 write's outbox entry MUST be inserted in the same transaction as the write.
''')
s=s.replace('### Rationale\n','''### Rationale

Cached writes are acknowledged independently of bd connectivity. Committing each cached write with its outbox entry preserves the work for later delivery. Forwarded writes belong to REQ-BDC-1126 and are outside these cached-write duties.
''')
s=s.replace('### Success Criteria','''### Success Criteria

**Acceptance Criteria:**

- [ ] An admitted request to a cached write operation leaves its write in the local store.
- [ ] With bd unavailable or its responses withheld by a controlled adapter, an admitted cached write receives its local answer without a bd call.
- [ ] The local write and its outbox entry commit together; failure before commit leaves neither committed.
- [ ] Requests refused with 400, 404 or 409 are outside admission and leave local write and outbox state unchanged.''')
f.write_text(s.rstrip()+'\n')
(w/'concern-check.json').write_text(json.dumps({'concern':b['concern'],'statement_limit':3,'source_duties':[{'n':1,'duty':'Commit each admitted cached write locally.','same_concern':True},{'n':2,'duty':'Answer each admitted cached write without contacting bd.','same_concern':True},{'n':3,'duty':'Commit the outbox entry in the write transaction.','same_concern':True}],'admission':'400/404/409 refusals classify requests outside admitted cached writes; their unchanged state is part of source-defined admission, not another independent duty.','forwarding':'Owned by REQ-BDC-1126, not omitted from the corpus.'},indent=2)+'\n')
j=Namespace('urn:judge-jev:ontology#');g=Graph().parse(json.loads(Path('.sc/judge-jev/review/final-freeze.json').read_text())['definitions']);ng=Graph().parse('.sc/judge-jev/author/NFR-BDC-1101/rewrite-branch-scopes/definitions.ttl')
provider=Graph();own=Graph();provider.bind('jj',j);own.bind('jj',j)
terms=['local store','daemon','bd','outbox entry','/v0']
for n,t in enumerate(terms):
 ds=[d for d in g.subjects(RDF.type,j.Definition) if str(g.value(d,j['term']))==t];assert len(ds)==1,(t,ds)
 d=ds[0]
 for p,o in g.predicate_objects(d):
  if p!=j.attachedTo: provider.add((d,p,o))
 a=URIRef('urn:judge-jev:attachment:beads-cache/REQ-BDC-1108/branch-scopes/provider/'+str(n))
 for triple in [(a,RDF.type,j.Attachment),(a,j.record,URIRef('urn:raptor:repo:beads-cache#REQ-BDC-1108')),(a,j.definition,d)]:own.add(triple)
ds=[d for d in ng.subjects(RDF.type,j.Definition) if str(ng.value(d,j['term']))=='cached /v0 write operations'];assert len(ds)==1
d=ds[0]
for p,o in ng.predicate_objects(d):
 if p!=j.attachedTo: provider.add((d,p,o))
a=URIRef('urn:judge-jev:attachment:beads-cache/REQ-BDC-1108/branch-scopes/provider/cached-ops')
for triple in [(a,RDF.type,j.Attachment),(a,j.record,URIRef('urn:raptor:repo:beads-cache#REQ-BDC-1108')),(a,j.definition,d)]:own.add(triple)
d=URIRef('urn:judge-jev:definition:beads-cache/REQ-BDC-1108/branch-scopes/admitted-cached-write');a=URIRef('urn:judge-jev:attachment:beads-cache/REQ-BDC-1108/branch-scopes/own/admitted-cached-write')
text='A request to one of the cached /v0 write operations that the daemon accepts after its project check and local validation. A request refused with 400, 404 or 409 is not admitted and changes nothing.'
for triple in [(d,RDF.type,j.Definition),(d,j['term'],Literal('admitted cached /v0 write')),(d,j.text,Literal(text)),(d,j.source,Literal('docs/plans/phase-e/record-briefs.json')),(d,j.attachedTo,a),(a,RDF.type,j.Attachment),(a,j.record,URIRef('urn:raptor:repo:beads-cache#REQ-BDC-1108'))]:own.add(triple)
own.serialize(w/'definitions.ttl',format='turtle');provider.serialize(w/'providers.ttl',format='turtle')
