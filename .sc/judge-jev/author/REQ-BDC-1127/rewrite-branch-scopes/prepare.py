# /// script
# dependencies = ["rdflib"]
# ///
import json
from pathlib import Path
from rdflib import Graph, Namespace, RDF, Literal, URIRef

root = Path.cwd()
w = Path('.sc/judge-jev/author/REQ-BDC-1127/rewrite-branch-scopes')
i = json.loads((w/'input.json').read_text())
f = Path(i['file'])
assert not f.exists(), 'new target must be absent'
draft = Path(i['template_draft']).read_text()
for key in ['id','title','status','version','created','last_updated','owner']:
    assert str(i['vars'][key]) in draft, key
assert '## REQ-BDC-1127:' in draft
text = draft.replace('### Requirement Statement', '''### Requirement Statement

**MUST NOT statements:**

- A forwarded write MUST NOT be committed to the local store.
- A forwarded write MUST NOT be queued in the durable outbox.
''').replace('### Rationale', '''### Rationale

A forwarded write is handled by bd rather than the cached-write persistence path. Its effect reaches the cache through the ordinary pull described by REQ-BDC-1111; this explains the path and imposes no separate refresh obligation.
''').replace('### Success Criteria', '''### Success Criteria

**Acceptance criteria:**

- [ ] Handling a controlled forwarded write does not apply that write to the local store.
- [ ] Handling a controlled forwarded write leaves no durable outbox record queuing that write.
''')
f.write_text(text.rstrip()+'\n')

j = Namespace('urn:judge-jev:ontology#')
repo = URIRef('urn:raptor:repo:beads-cache#REQ-BDC-1127')
freeze = json.loads(Path('.sc/judge-jev/review/final-freeze.json').read_text())
g = Graph().parse(freeze['definitions'])
own, providers = Graph(), Graph()
terms = ['local store','durable outbox','bd','daemon']
used = []
for term in terms:
    matches = [d for d in g.subjects(j['term'], Literal(term))]
    if len(matches) != 1: raise ValueError((term,matches))
    d = matches[0]
    for p,o in g.predicate_objects(d):
        if p != j.attachedTo: providers.add((d,p,o))
    a = URIRef('urn:judge-jev:attachment:beads-cache/REQ-BDC-1127/branch-scopes/provider/'+str(len(used)))
    own.add((a,RDF.type,j.Attachment)); own.add((a,j.record,repo)); own.add((a,j.definition,d))
    used.append({'term':term,'iri':str(d),'text':str(g.value(d,j.text))})
d = URIRef('urn:judge-jev:definition:beads-cache/REQ-BDC-1127/branch-scopes/forwarded-write')
a = URIRef('urn:judge-jev:attachment:beads-cache/REQ-BDC-1127/branch-scopes/forwarded-write')
own.add((d,RDF.type,j.Definition));own.add((d,j['term'],Literal('forwarded write')))
own.add((d,j.text,Literal('A write request for an operation that the daemon does not cache, forwarded unchanged to bd under REQ-BDC-1126.')))
own.add((d,j.source,Literal('docs/plans/phase-e/record-briefs.json')))
own.add((d,j.attachedTo,a));own.add((a,RDF.type,j.Attachment));own.add((a,j.record,repo))
for graph,path in [(own,w/'definitions.ttl'),(providers,w/'providers.definitions.ttl')]:
    graph.bind('jj',j);graph.serialize(path,format='turtle')
check={'record_id':i['record_id'],'source':i['source'],'concern':i['concern'],'statement_limit':2,
       'outcome':'clear','duties':[{'statement':1,'duty':'No local-store commitment of a forwarded write','concern_match':True},
                                 {'statement':2,'duty':'No durable-outbox queuing of a forwarded write','concern_match':True}],
       'rationale_classification':'Owner explicitly labels the ordinary-pull sentence rationale only, not an obligation.',
       'ruling':'01MAGPF5YGYT7A39GFT4BC1G2Q, abec669',
       'reused_terms':used,'new_terms':['forwarded write'],'render_count':1,'edits_after_live_judging':0}
(w/'concern-check.json').write_text(json.dumps(check,indent=2)+'\n')
print('Fresh source-authored target and consumer/provider definitions prepared.')
