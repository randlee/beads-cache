# /// script
# dependencies = ["rdflib"]
# ///
"""Author the owner-split proxy-response record from its supplied scaffold."""
import json
from pathlib import Path
from rdflib import Graph,Namespace,URIRef,Literal,RDF
W=Path('.sc/judge-jev/author/REQ-BDC-1126/rewrite-branch-scopes-v2')
x=json.loads((W/'input.json').read_text());f=Path(x['file']);assert not f.exists()
rid=x['record_id'];JJ=Namespace('urn:judge-jev:ontology#');record=URIRef('urn:raptor:repo:beads-cache#'+rid)
statements=[
 'While bd is reachable, the daemon MUST answer each offered uncached /v0 request with bd\'s response obtained by forwarding that request unchanged to bd.',
 'While bd is unreachable, an offered uncached /v0 request MUST receive bd\'s 503 problem body with code `db_unavailable`.',
 'A request for an undefined /v0 operation MUST receive bd\'s 404 problem body whether or not bd is reachable.',
]
criteria=[
 'For an offered operation the daemon does not cache, supply a controlled bd response while bd is reachable; observe the unchanged forwarded request and the returned bd response.',
 'With bd unreachable, request an offered operation the daemon does not cache; the answer is HTTP 503 in bd\'s problem format with code db_unavailable.',
 'Request an operation absent from bd 1.4.2\'s spec with bd reachable and then unreachable; both answers use bd\'s HTTP 404 problem body.',
]
check={'record_id':rid,'concern':x['concern'],'statement_limit':3,'duties':[
 {'source_clause':1,'obligation':'One response duty whose required source is the unchanged forwarded request/response exchange. The forwarding source qualifies the answer, just as a named file qualifies a required output value.','concern_fit':True},
 {'source_clause':2,'obligation':'One offline response duty with specified status, format and code.','concern_fit':True},
 {'source_clause':3,'obligation':'One undefined-operation response duty independent of availability.','concern_fit':True},
],'independent_duties':3,'scope_check':'The former two persistence prohibitions are absent and remain owned by the new owner-designated REQ-BDC-1127.','source':x['source'],'outcome':'pass intake'}
(W/'concern-check.json').write_text(json.dumps(check,indent=2)+'\n')
s=Path(x['template_draft']).read_text()
assert '## '+rid+':' in s
for key in ['status','version','created','last_updated','owner']:
 assert str(x['vars'][key]) in s,key
s=s.replace('### Requirement Statement','### Requirement Statement\n\n**MUST statements:**\n\n'+'\n'.join('- '+v for v in statements))
s=s.replace('### Rationale','### Rationale\n\nRequests outside the cached operation set use bd\'s behavior while bd is reachable. A defined operation whose upstream is unavailable is distinguished from an operation that bd does not define.')
s=s.replace('### Success Criteria','### Success Criteria\n\n**Acceptance Criteria:**\n\n'+'\n'.join('- [ ] '+v for v in criteria))
f.write_text(s.rstrip()+'\n')
(W/'draft-content.json').write_text(json.dumps({'must':statements,'acceptance_criteria':criteria},indent=2)+'\n')
active=Graph().parse('.sc/judge-jev/review/r3/definitions-v2.ttl')
nfr=Graph().parse('.sc/judge-jev/author/NFR-BDC-1101/rewrite-branch-scopes/definitions.ttl')
providers=Graph();own=Graph();lookups=[]
terms=['/v0','bd','daemon','problem+json',"bd's 404 problem body",'cached /v0 read operations','cached /v0 write operations']
for i,term in enumerate(terms):
 g=nfr if term.startswith('cached /v0') else active
 matches=[d for d in g.subjects(RDF.type,JJ.Definition) if str(g.value(d,JJ['term']))==term]
 assert len(matches)==1,(term,matches)
 d=matches[0]
 for triple in g.triples((d,None,None)):
  if triple[1]!=JJ.attachedTo:providers.add(triple)
 a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes-v2/provider/{i}')
 own.add((a,RDF.type,JJ.Attachment));own.add((a,JJ.record,record));own.add((a,JJ.definition,d))
 lookups.append({'term':term,'iri':str(d),'text':str(g.value(d,JJ.text)),'source':str(g.value(d,JJ.source))})
new=[
 ('offered uncached /v0 request','A request for an operation defined in bd 1.4.2\'s openapi.v0.yaml, other than the cached /v0 read operations and cached /v0 write operations.'),
 ('undefined /v0 operation','An operation that bd 1.4.2\'s openapi.v0.yaml does not define.'),
 ("bd's 503 problem body",'The bd 1.4.2 problem+json response with HTTP status 503 for an unreachable database.'),
 ('db_unavailable','The bd 1.4.2 error code for an unreachable database.'),
]
for i,(term,text) in enumerate(new):
 d=URIRef(f'urn:judge-jev:definition:beads-cache/{rid}/branch-scopes-v2/{i}')
 a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes-v2/own/{i}')
 own.add((d,RDF.type,JJ.Definition));own.add((d,JJ['term'],Literal(term)));own.add((d,JJ.text,Literal(text)));own.add((d,JJ.source,Literal('docs/plans/phase-e/record-briefs.json')));own.add((d,JJ.attachedTo,a))
 own.add((a,RDF.type,JJ.Attachment));own.add((a,JJ.record,record))
for g,p in [(own,W/'definitions.ttl'),(providers,W/'providers.ttl')]:g.bind('jj',JJ);g.serialize(p,format='turtle')
(W/'term-lookups.json').write_text(json.dumps(lookups,indent=2)+'\n')
print('Wrote three source duties and private provider/consumer definitions')
