# /// script
# dependencies = ["rdflib"]
# ///
import json
from pathlib import Path
from rdflib import Graph, Namespace, RDF, URIRef, Literal
W=Path('.sc/judge-jev/author/ADR-BDC-1103/rewrite-branch-scopes')
b=json.loads((W/'input.json').read_text());rid=b['record_id'];f=Path(b['file']);assert not f.exists()
s=(W/'template-draft.md').read_text()
assert f'## {rid}: {b["vars"]["title"]}' in s
assert '**Status:** Approved' in s
s=s.replace('### Context\n\n','''### Context

bd is slow, and VPN or Wi-Fi connections can drop. Cached operations need to continue without waiting on bd, while an acknowledged cached write must survive a crash. The write path must distinguish those local guarantees from operations forwarded to bd.

''')
s=s.replace('### Decision\n\n','''### Decision

Use the cache as the local source of truth for cached operations (REQ-BDC-1106). Commit each cached write to the local store and its durable outbox in the same transaction; the pusher delivers that write to bd. A write forwarded under REQ-BDC-1126 executes at bd without a local commit or outbox entry, as REQ-BDC-1127 specifies.

''')
s=s.replace('### Rationale\n\n','''### Rationale

Local completion lets cached operations proceed despite bd latency or a dropped connection. Committing the durable outbox with the cached write preserves that write across a crash. The forwarded path leaves uncached writes with bd instead of recording them as cached writes.

''')
s=s.replace('### Consequences','''### Consequences

**Positive:**

- Cached reads and writes answer without waiting on bd and keep working when the VPN or Wi-Fi drops.
- An acknowledged cached write survives a crash because its outbox entry commits with it.

**Negative:**

- bd sees local writes late, so other bd users read stale data until the pusher delivers them.
- The cache can diverge from bd, creating conflicts that someone must resolve.
- The durable outbox, pusher and conflict tables are code and storage the cache must own and test.

### Alternatives Considered

#### Alternative 1: Write-through to bd

**Why Rejected:**

It makes cached writes wait on bd.

#### Alternative 2: Queue outside the transaction

**Why Rejected:**

A crash can lose a write whose queue entry was not committed with it.
''')
f.write_text(s.rstrip()+'\n')
j=Namespace('urn:judge-jev:ontology#');repo=Namespace('urn:raptor:repo:beads-cache#')
freeze=json.loads(Path('.sc/judge-jev/review/final-freeze.json').read_text());old=Graph().parse(freeze['definitions'])
extra=Graph().parse('.sc/judge-jev/author/NFR-BDC-1101/rewrite-branch-scopes/definitions.ttl')
lookup=old+extra
own=Graph();providers=Graph();own.bind('jj',j);providers.bind('jj',j)
terms=['bd','cache','local store','durable outbox','outbox entry','pusher','conflict','cached /v0 read operations','cached /v0 write operations']
lookup_evidence=[]
for i,term in enumerate(terms):
 ds=[d for d in lookup.subjects(j['term'],None) if str(lookup.value(d,j['term']))==term]
 assert ds,term
 bodies={str(lookup.value(d,j.text)) for d in ds};assert len(bodies)==1,(term,bodies)
 d=ds[0];a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes/provider/{i}')
 own.add((a,RDF.type,j.Attachment));own.add((a,j.record,repo[rid]));own.add((a,j.definition,d))
 for t in lookup.triples((d,None,None)):
  if t[1]!=j.attachedTo:providers.add(t)
 lookup_evidence.append({'term':term,'definition':str(d),'text':next(iter(bodies))})
new=[('cached operations','The cached /v0 read operations and cached /v0 write operations of REQ-BDC-1106, rather than operations forwarded to bd.'),('cached write','An admitted request to a cached /v0 write operation of REQ-BDC-1106 after the project check and local validation. Requests answered with 400, 404 or 409 are not admitted cached writes.')]
for i,(term,text) in enumerate(new):
 d=URIRef(f'urn:judge-jev:definition:beads-cache/{rid}/branch-scopes/{i}');a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes/own/{i}')
 own.add((d,RDF.type,j.Definition));own.add((d,j['term'],Literal(term)));own.add((d,j.text,Literal(text)));own.add((d,j.source,Literal('docs/plans/phase-e/record-briefs.json')))
 own.add((a,RDF.type,j.Attachment));own.add((a,j.record,repo[rid]));own.add((a,j.definition,d))
own.serialize(W/'definitions.ttl',format='turtle');providers.serialize(W/'providers.ttl',format='turtle')
(W/'source-check.json').write_text(json.dumps({'record_id':rid,'concern':b['concern'],'source':b['source'],'source_commit':'3e49dbc','scope':'Decision and both positive guarantees apply only to cached operations; forwarded writes remain bd-owned.','alternatives':['Write-through to bd: blocks on bd','Queue outside transaction: loses writes on crash'],'render_count':1,'record_edits_after_draft':0,'reused_terms':lookup_evidence,'new_terms':[{'term':t,'text':x}for t,x in new]},indent=2)+'\n')
