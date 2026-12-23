# /// script
# dependencies = ["rdflib"]
# ///
import json
from pathlib import Path
from rdflib import Graph,Namespace,URIRef,Literal,RDF
W=Path('.sc/judge-jev/author/REQ-BDC-1126/rewrite-branch-scopes-v3');x=json.loads((W/'input.json').read_text());f=Path(x['file']);assert not f.exists()
rid=x['record_id'];JJ=Namespace('urn:judge-jev:ontology#');record=URIRef('urn:raptor:repo:beads-cache#'+rid)
prefix="For a request that has passed the daemon's mount, project and protocol validation, "
statements=[prefix+"while bd is reachable, the daemon MUST answer each offered uncached /v0 request with bd's response obtained by forwarding that request unchanged to bd.",prefix+"while bd is unreachable, an offered uncached /v0 request MUST receive bd's 503 problem body with code `db_unavailable`.",prefix+"a request for an undefined /v0 operation MUST receive bd's 404 problem body whether or not bd is reachable."]
criteria=["For an offered uncached request that passes mount, project and protocol validation, supply a controlled bd response while bd is reachable; observe the unchanged forwarded request and the returned bd response.","With bd unreachable, an offered uncached request that passes mount, project and protocol validation receives HTTP 503 in bd's problem format with code db_unavailable.","An undefined-operation request that passes mount, project and protocol validation receives bd's HTTP 404 problem body with bd reachable and unreachable. Requests refused by that validation receive the validation refusal instead of these 404 or 503 responses."]
check={'record_id':rid,'concern':x['concern'],'statement_limit':3,'independent_duties':3,'source':x['source'],'duties':[{'statement':1,'concern_fit':True,'obligation':'One answer duty sourced from the unchanged forwarded request/response exchange, conditional on prior validation and reachability.'},{'statement':2,'concern_fit':True,'obligation':'One specified unavailable response duty, conditional on prior validation and unreachability.'},{'statement':3,'concern_fit':True,'obligation':'One specified undefined-operation response duty, conditional on prior validation.'}],'precedence_check':'All three statements explicitly require prior mount, project and protocol validation. Validation refusals therefore fall outside all three response duties. No additional independent validation duty is introduced.','outcome':'pass intake'}
(W/'concern-check.json').write_text(json.dumps(check,indent=2)+'\n')
s=Path(x['template_draft']).read_text();assert '## '+rid+':' in s
for k in ['status','version','created','last_updated','owner']:assert str(x['vars'][k]) in s
s=s.replace('### Requirement Statement','### Requirement Statement\n\n**MUST statements:**\n\n'+'\n'.join('- '+v for v in statements)).replace('### Rationale',"### Rationale\n\nMount, project and protocol validation precedes the proxy response rules, so validation refusals retain their own response. Requests outside the cached operation set use bd's behavior while bd is reachable. A defined operation whose upstream is unavailable is distinguished from an operation that bd does not define.").replace('### Success Criteria','### Success Criteria\n\n**Acceptance Criteria:**\n\n'+'\n'.join('- [ ] '+v for v in criteria));f.write_text(s.rstrip()+'\n');(W/'draft-content.json').write_text(json.dumps({'must':statements,'acceptance_criteria':criteria},indent=2)+'\n')
active=Graph().parse('.sc/judge-jev/review/branch-scopes/definitions.ttl');providers=Graph();own=Graph();lookups=[]
terms=['/v0','bd','daemon','problem+json',"bd's 404 problem body",'cached /v0 read operations','cached /v0 write operations','offered uncached /v0 request','undefined /v0 operation',"bd's 503 problem body",'db_unavailable']
for i,term in enumerate(terms):
 matches=[d for d in active.subjects(RDF.type,JJ.Definition) if str(active.value(d,JJ['term']))==term];assert len(matches)==1,(term,matches)
 d=matches[0]
 for triple in active.triples((d,None,None)):
  if triple[1]!=JJ.attachedTo:providers.add(triple)
 a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes-v3/provider/{i}');own.add((a,RDF.type,JJ.Attachment));own.add((a,JJ.record,record));own.add((a,JJ.definition,d));lookups.append({'term':term,'iri':str(d),'text':str(active.value(d,JJ.text)),'source':str(active.value(d,JJ.source))})
term='mount, project and protocol validation';matches=[d for d in active.subjects(RDF.type,JJ.Definition) if str(active.value(d,JJ['term']))==term];assert not matches
D=URIRef(f'urn:judge-jev:definition:beads-cache/{rid}/branch-scopes-v3/validation');A=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes-v3/validation');own.add((D,RDF.type,JJ.Definition));own.add((D,JJ['term'],Literal(term)));own.add((D,JJ.text,Literal("The daemon's checks of the request's mount, project and protocol before the forwarding response rules apply; the project check is the Bd-Project-Id check of REQ-BDC-1105.")));own.add((D,JJ.source,Literal('docs/plans/phase-e/record-briefs.json')));own.add((D,JJ.attachedTo,A));own.add((A,RDF.type,JJ.Attachment));own.add((A,JJ.record,record))
for g,p in [(own,W/'definitions.ttl'),(providers,W/'providers.ttl')]:g.bind('jj',JJ);g.serialize(p,format='turtle')
(W/'term-lookups.json').write_text(json.dumps(lookups,indent=2)+'\n');print('Fresh candidate written from source, three conditional duties; private canonical provider graph prepared.')
