# /// script
# dependencies = ["rdflib"]
# ///
import json
from pathlib import Path
from rdflib import Graph,Namespace,URIRef,Literal,RDF
W=Path('.sc/judge-jev/author/REQ-BDC-1120/rewrite-branch-scopes');x=json.loads((W/'input.json').read_text());F=Path(x['file']);assert not F.exists()
JJ=Namespace('urn:judge-jev:ontology#');rid=x['record_id'];record=URIRef('urn:raptor:repo:beads-cache#'+rid)
statements=[
 'Each mount MUST have its own SQLite file in the data directory.',
 'A mount\'s SQLite file MUST be opened on the first request to a cached operation for that mount.',
 'A mount\'s SQLite file MUST be closed after 1 hour with no request to a cached operation for that mount.',
 'A request to a cached operation for a mount whose SQLite file was closed MUST reopen that file.',
]
criteria=[
 'For two distinct database-and-branch mounts, observe a distinct SQLite file for each in the data directory.',
 'Deliver the first cached-operation request to a mount and observe its file open. A forwarded request does not trigger opening.',
 'With controlled time, advance one hour after the latest cached-operation request and observe the file close; forwarded requests do not extend this interval.',
 'Deliver a cached-operation request for a mount whose file was closed and observe that same file reopen.',
]
check={'record_id':rid,'concern':x['concern'],'statement_limit':4,'source':x['source'],'outcome':'pass intake','independent_duties':4,'duties':[{'source_clause':i+1,'statement':s,'concern_fit':True} for i,s in enumerate(statements)],'boundary_assessment':'Only cached-operation requests count as the events driving the opening, idle interval and reopening transitions. Forwarded requests are excluded from those trigger events, not new lifecycle duties.','owner_resolution':'fb25b75 explicitly makes answering from local store rationale, owned by NFR-BDC-1101; it is not a fifth duty here.'}
(W/'concern-check.json').write_text(json.dumps(check,indent=2)+'\n')
s=Path(x['template_draft']).read_text();assert '## '+rid+':' in s
for k in ['status','version','created','last_updated','owner']:assert x['vars'][k] in s
s=s.replace('### Requirement Statement','### Requirement Statement\n\n**MUST statements:**\n\n'+'\n'.join('- '+v for v in statements))
s=s.replace('### Rationale','### Rationale\n\nOnly requests to cached operations drive the file lifecycle; forwarded requests under REQ-BDC-1126 do not count as opening, idle-interval or reopening events. Answering a request from the local store is governed by NFR-BDC-1101.')
s=s.replace('### Success Criteria','### Success Criteria\n\n**Acceptance Criteria:**\n\n'+'\n'.join('- [ ] '+v for v in criteria));F.write_text(s.rstrip()+'\n')
(W/'draft-content.json').write_text(json.dumps({'must':statements,'acceptance_criteria':criteria},indent=2)+'\n')
g=Graph().parse('.sc/judge-jev/review/branch-scopes/definitions.ttl');p=Graph();o=Graph();lookups=[]
for i,term in enumerate(['SQLite file','data directory','Dolt database','cached /v0 read operations','cached /v0 write operations']):
 ds=[d for d in g.subjects(RDF.type,JJ.Definition) if str(g.value(d,JJ['term']))==term];assert len(ds)==1,(term,ds);d=ds[0]
 for t in g.triples((d,None,None)):
  if t[1]!=JJ.attachedTo:p.add(t)
 a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes/provider/{i}');o.add((a,RDF.type,JJ.Attachment));o.add((a,JJ.record,record));o.add((a,JJ.definition,d));lookups.append({'term':term,'iri':str(d),'text':str(g.value(d,JJ.text)),'source':str(g.value(d,JJ.source))})
for i,(term,txt) in enumerate([('mount','One Dolt database and one branch served at the mount root specified by REQ-BDC-1105.'),('cached operation','One of the cached /v0 read operations or cached /v0 write operations of REQ-BDC-1106. Only requests to these operations count as opening, idle-interval and reopening events; forwarded requests under REQ-BDC-1126 do not.')]):
 d=URIRef(f'urn:judge-jev:definition:beads-cache/{rid}/branch-scopes/{i}');a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes/own/{i}');o.add((d,RDF.type,JJ.Definition));o.add((d,JJ['term'],Literal(term)));o.add((d,JJ.text,Literal(txt)));o.add((d,JJ.source,Literal('docs/plans/phase-e/record-briefs.json')));o.add((d,JJ.attachedTo,a));o.add((a,RDF.type,JJ.Attachment));o.add((a,JJ.record,record))
for gg,path in [(p,W/'providers.ttl'),(o,W/'definitions.ttl')]:gg.bind('jj',JJ);gg.serialize(path,format='turtle')
(W/'term-lookups.json').write_text(json.dumps(lookups,indent=2)+'\n')
print('Authored four lifecycle statements from supplied template and private definitions')
