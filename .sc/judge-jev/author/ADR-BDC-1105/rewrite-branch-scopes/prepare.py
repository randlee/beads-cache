# /// script
# dependencies = ["rdflib"]
# ///
import json
from pathlib import Path
from rdflib import Graph,Namespace,RDF,URIRef,Literal
W=Path('.sc/judge-jev/author/ADR-BDC-1105/rewrite-branch-scopes')
x=json.loads((W/'input.json').read_text());rid=x['record_id'];f=Path(x['file']);assert not f.exists()
s=Path(x['template_draft']).read_text()
assert f'## {rid}: {x["vars"]["title"]}' in s
for k in ['status','version','created','last_updated','owner','decision_date']:assert str(x['vars'][k]) in s,k
parts={
'Context':"""The MVP needs a transport to bd that works without starting a server. The bd CLI already works, but each invocation starts a process and is slow. Forwarding uncached /v0 operations requires bd's HTTP messages, which sc-bd-http speaks; a remote bd server is not yet available in every deployment. The transport choice must support the MVP and later remote forwarding without making the daemon supervise bd serve.""",
'Decision':"""Use sc-bd-cli as the MVP transport to bd. Use sc-bd-http for a configured remote bd server and as the only transport that forwards uncached /v0 operations under REQ-BDC-1126. The daemon never supervises bd serve.""",
'Rationale':"""The CLI provides a working MVP without a server to start. Configuring a remote bd server enables sc-bd-http and its /v0 forwarding path. This follows the owner's decision that the bd CLI is for the MVP. Monty is for scripted jobs and hooks, such as the conflict hook and sync rules, rather than calling bd.""",
'Consequences':"""**Positive:**

- The MVP needs no bd server.
- When a remote bd server is configured, sc-bd-http supports forwarding and is covered by the same contract suite as sc-bd-cli.

**Negative:**

- Each bd CLI call starts a process and is slow. Callers of cached operations do not wait for this cost, but the pusher pays it; callers of forwarded operations wait on bd.
- Under sc-bd-cli, no operation is forwarded, so uncached operations answer `db_unavailable`.
- Both transports must pass one contract suite.

### Alternatives Considered

#### Alternative 1: Supervise a local bd serve

**Why Rejected:**

It adds process management outside sc-invoke's scope.

#### Alternative 2: HTTP only for the MVP

**Why Rejected:**

A remote bd server is not yet available everywhere the MVP must run.

#### Alternative 3: Call bd through monty-invoke

**Why Rejected:**

The owner declined this: Monty is for scripted jobs and hooks, including the conflict hook and sync rules, rather than calling bd."""
}
for heading in ['Context','Decision','Rationale']:
 s=s.replace('### '+heading+'\n\n','### '+heading+'\n\n'+parts[heading]+'\n\n')
s=s.replace('### Consequences','### Consequences\n\n'+parts['Consequences'])
f.write_text(s.rstrip()+'\n')
JJ=Namespace('urn:judge-jev:ontology#');repo=URIRef('urn:raptor:repo:beads-cache#'+rid)
g=Graph().parse('.sc/judge-jev/review/branch-scopes/definitions.ttl');own=Graph();providers=Graph();lookups=[]
terms=['bd','sc-bd-cli','sc-bd-http','daemon','bd serve','/v0','cached operations','pusher','monty-invoke','Monty','sc-invoke','db_unavailable','cached /v0 read operations','cached /v0 write operations']
for i,t in enumerate(terms):
 ds=[d for d in g.subjects(RDF.type,JJ.Definition) if str(g.value(d,JJ['term']))==t]
 assert ds,t
 assert len({(str(g.value(d,JJ.text)),str(g.value(d,JJ.source))) for d in ds})==1,t
 d=ds[0];a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes/provider/{i}')
 own.add((a,RDF.type,JJ.Attachment));own.add((a,JJ.record,repo));own.add((a,JJ.definition,d))
 for triple in g.triples((d,None,None)):
  if triple[1]!=JJ.attachedTo:providers.add(triple)
 lookups.append({'term':t,'iri':str(d),'text':str(g.value(d,JJ.text)),'source':str(g.value(d,JJ.source))})
for gr,name in [(own,'definitions.ttl'),(providers,'providers.ttl')]:gr.bind('jj',JJ);gr.serialize(W/name,format='turtle')
(W/'term-lookups.json').write_text(json.dumps(lookups,indent=2)+'\n')
(W/'draft-content.json').write_text(json.dumps(parts,indent=2)+'\n')
(W/'source-check.json').write_text(json.dumps({'record_id':rid,'concern':x['concern'],'source':x['source'],'source_commit':'ac1d460','scope_check':'One transport architecture decision: MVP CLI, remote HTTP forwarding, no supervised bd serve. All three alternatives and both consequence categories retained. No new duties inserted.','render_count':1,'candidate_write_count':1,'record_edits_after_render':0,'quality_edits':[]},indent=2)+'\n')
print('Fresh ADR candidate authored from scaffold; private provider attachments written')
