# /// script
# dependencies = ["rdflib"]
# ///
import json
from pathlib import Path
from rdflib import Graph,Namespace,URIRef,RDF
W=Path('.sc/judge-jev/author/REQ-BDC-1123/rewrite-branch-scopes');x=json.loads((W/'input.json').read_text());f=Path(x['file']);assert not f.exists()
s=[
'An admitted /v0 claim made while bd is unreachable MUST be answered as successful from the local store.',
'When bd later refuses an admitted /v0 claim made while bd was unreachable, the cache MUST set the claim’s outbox entry to state `resolved`.',
'When bd refuses an admitted /v0 claim made while bd was unreachable and still holds the issue, the cache MUST replace the local issue row with bd’s current row.',
'When bd refuses an admitted /v0 claim made while bd was unreachable with `404 not_found`, the cache MUST remove the local issue row unless the issue has a pending outbox entry or an open conflict.'
]
a=[
'With bd unreachable, an admitted /v0 claim returns success from the local store.',
'After bd refuses that claim, its outbox entry has state resolved.',
'If bd still holds the issue when it refuses the claim, the local issue row equals bd’s current row.',
'If bd refuses the claim with 404 not_found, the local issue row is removed when there is no remaining pending outbox entry or open conflict; it remains while either retention condition holds.'
]
t=Path(x['template_draft']).read_text();assert '## REQ-BDC-1123:' in t
for k in ['status','version','created','last_updated','owner']:assert x['vars'][k] in t
r='ANC-012 and owner decision D-1 establish that an admitted offline claim stands locally: “if claim succeeds offline, we move on.” A later refusal resolves the entry. REQ-BDC-1112 explains why that refusal is not a conflict; REQ-BDC-1109 governs release of later entries. A 404 refusal reports a bd deletion, subject to REQ-BDC-1111’s retention rule for pending work and open conflicts.'
t=t.replace('### Requirement Statement','### Requirement Statement\n\n**MUST statements:**\n\n'+'\n'.join('- '+v for v in s)).replace('### Rationale','### Rationale\n\n'+r).replace('### Success Criteria','### Success Criteria\n\n**Acceptance Criteria:**\n\n'+'\n'.join('- [ ] '+v for v in a))
f.write_text(t.rstrip()+'\n');(W/'draft-content.json').write_text(json.dumps({'must':s,'acceptance_criteria':a},indent=2)+'\n')
(W/'concern-check.json').write_text(json.dumps({'record_id':x['record_id'],'concern':x['concern'],'statement_limit':4,'independent_duties':4,'duties':[{'source_clause':i+1,'obligation':s[i],'concern_fit':True} for i in range(4)],'source':x['source'],'outcome':'pass intake','deletion_guard_source':'Raptor imported REQ-BDC-1111 S3/S4; explicit under REQ-BDC-1111(3) reference in owner brief.'},indent=2)+'\n')
g=Graph().parse('.sc/judge-jev/review/branch-scopes/definitions.ttl');j=Namespace('urn:judge-jev:ontology#');own=Graph();providers=Graph();record=URIRef('urn:raptor:repo:beads-cache#REQ-BDC-1123');lookups=[]
terms=['bd','local store','outbox entry','resolved','/v0 write','conflict','admitted /v0 claim','pending outbox entry','open conflict']
for i,term in enumerate(terms):
 ds=[d for d in g.subjects(RDF.type,j.Definition) if str(g.value(d,j['term']))==term];assert len(ds)==1,(term,ds);d=ds[0]
 for tr in g.triples((d,None,None)):
  if tr[1]!=j.attachedTo:providers.add(tr)
 at=URIRef(f'urn:judge-jev:attachment:beads-cache/REQ-BDC-1123/branch-scopes/provider/{i}')
 own.add((at,RDF.type,j.Attachment));own.add((at,j.record,record));own.add((at,j.definition,d))
 lookups.append({'term':term,'iri':str(d),'text':str(g.value(d,j.text)),'source':str(g.value(d,j.source))})
for gg,p in [(own,W/'definitions.ttl'),(providers,W/'providers.ttl')]:gg.bind('jj',j);gg.serialize(p,format='turtle')
(W/'term-lookups.json').write_text(json.dumps(lookups,indent=2)+'\n')
