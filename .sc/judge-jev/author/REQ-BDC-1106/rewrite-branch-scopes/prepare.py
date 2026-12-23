import json,re,subprocess
from pathlib import Path
from rdflib import Graph,Namespace,RDF,URIRef,Literal
w=Path('.sc/judge-jev/author/REQ-BDC-1106/rewrite-branch-scopes')
b=json.loads((w/'input.json').read_text()); rid=b['record_id']; f=Path(b['file']); assert not f.exists()
text=Path(b['template_draft']).read_text()
for val in b['vars'].values(): assert str(val) in text
cached=['issues.list','issues.get','ready.list','ready.count','blocked.list','dependencies.blocking','issues.related','dependencies.list','issues.create','issues.batchCreate','issues.update','issues.claim','issues.claimNext','issues.release','issues.heartbeat','issues.batchClose','issues.close','issues.reopen','issues.delete','dependencies.add','dependencies.remove','issues.addComment','project.enforce']
spec=(w/'spec-capabilities.txt').read_text()
assert all('`'+token+'`' in spec for token in cached)
assert '`context.get`' not in spec
must=["GET /v0/beads/context MUST advertise all cached capability tokens.","While bd is reachable, GET /v0/beads/context MUST advertise every capability token reported by bd's context response."]
text=text.replace('### Requirement Statement\n','### Requirement Statement\n\n**MUST statements:**\n\n'+''.join('- '+s+'\n' for s in must)+'\n')
text=text.replace('### Rationale\n',"### Rationale\n\nCached operations remain discoverable independently of bd connectivity. When bd is reachable, clients also learn the capabilities it reports. Forwarding behavior belongs to REQ-BDC-1126.\n\n")
text=text.rstrip()+"\n\n**Acceptance Criteria:**\n\n- [ ] With bd unreachable, the returned context includes every cached capability token.\n- [ ] The returned context invents no capability token for the context route itself.\n- [ ] With bd reachable and reporting issues.query, the returned context includes issues.query as well as the cached capability tokens.\n"
f.write_text(text)
(w/'concern-check.json').write_text(json.dumps({'record_id':rid,'concern':b['concern'],'statement_limit':2,'duties':[{'statement':1,'duty':'Emit the cached capability tokens in the context advertisement','within_concern':True},{'statement':2,'duty':'Emit every upstream context capability token while bd is reachable','within_concern':True}],'unrelated_duties':[],'source':b['source'],'token_source':{'repository':'/Users/randlee/github/beads','commit':'ce62805ad0bad50d7dd811df43b2e604117c28d7','path':'internal/httpapi/spec/openapi.v0.yaml','property':'ContextResponse.capabilities.description','tokens':cached,'context_has_no_token':True}},indent=2)+'\n')
jj=Namespace('urn:judge-jev:ontology#'); old=Graph().parse('.sc/judge-jev/review/r3/definitions-v2.ttl'); providers=Graph(); own=Graph(); own.bind('jj',jj);providers.bind('jj',jj)
wanted=['GET /v0/beads/context','bd','capabilities','project.enforce']
for n,term in enumerate(wanted):
 nodes=[d for d in old.subjects(RDF.type,jj.Definition) if str(old.value(d,jj['term']))==term]
 assert len(nodes)==1,(term,nodes)
 d=nodes[0]
 for t in old.triples((d,None,None)):
  if t[1]!=jj.attachedTo: providers.add(t)
 a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes/provider/{n}')
 own.add((a,RDF.type,jj.Attachment));own.add((a,jj.record,URIRef('urn:raptor:repo:beads-cache#'+rid)));own.add((a,jj.definition,d))
new=[('cached capability tokens','The bd 1.4.2 capability tokens for the cached operations: '+', '.join(cached)+'. The served context route has no capability token.'),('capability token','A capability name in the capabilities array of a bd 1.4.2 context response.'),("bd's context response",'The response bd gives to GET /v0/beads/context.')]
for n,(term,meaning) in enumerate(new):
 d=URIRef(f'urn:judge-jev:definition:beads-cache/{rid}/branch-scopes/{n}');a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes/own/{n}')
 for triple in [(d,RDF.type,jj.Definition),(d,jj['term'],Literal(term)),(d,jj.text,Literal(meaning)),(d,jj.source,Literal('docs/plans/phase-e/record-briefs.json')),(d,jj.attachedTo,a),(a,RDF.type,jj.Attachment),(a,jj.record,URIRef('urn:raptor:repo:beads-cache#'+rid))]: own.add(triple)
own.serialize(w/'definitions.ttl',format='turtle');providers.serialize(w/'providers.ttl',format='turtle')
print('Fresh target and private definitions prepared; exact token vocabulary checked.')
