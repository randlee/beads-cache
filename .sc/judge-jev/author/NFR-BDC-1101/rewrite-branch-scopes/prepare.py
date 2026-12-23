# /// script
# dependencies = ["rdflib"]
# ///
import hashlib,json
from pathlib import Path
from rdflib import Graph, Namespace, Literal, RDF, URIRef
W=Path('.sc/judge-jev/author/NFR-BDC-1101/rewrite-branch-scopes')
x=json.loads((W/'input.json').read_text());f=Path(x['file']);assert not f.exists()
draft=Path(x['template_draft']).read_text()
assert '## NFR-BDC-1101:' in draft and '**Last Updated:** 2026-12-23' in draft
statements=[
'Requests to cached /v0 read operations MUST be answered from the local store without waiting on bd, including when bd is unreachable.',
'Requests to cached /v0 write operations MUST be answered from the local store without waiting on bd, including when bd is unreachable.'
]
text=draft.replace('### Requirement Statement\n','### Requirement Statement\n\n**MUST statements:**\n\n'+'\n'.join('- '+s for s in statements)+'\n')
text=text.replace('### Rationale\n','### Rationale\n\nCached operations remain available from the local store independently of bd connectivity. Forwarded operations are outside this responsiveness requirement.\n')
text=text.replace('### Success Criteria','### Success Criteria\n\n**Acceptance Criteria:**\n\n- [ ] With a controlled bd adapter withholding responses, each cached read operation returns the local-store answer before that adapter is released.\n- [ ] With a controlled bd adapter withholding responses, each cached write operation returns the local-store answer before that adapter is released.\n- [ ] With bd configured as unreachable, requests to cached read and cached write operations return local-store answers.\n')
f.write_text(text.rstrip()+'\n')
JJ=Namespace('urn:judge-jev:ontology#');R=URIRef('urn:raptor:repo:beads-cache#NFR-BDC-1101')
g=Graph().parse('.sc/judge-jev/review/r3/definitions-v2.ttl');own=Graph();providers=Graph()
terms=['/v0','local store','bd'];lookups=[]
for term in terms:
 nodes=[d for d in g.subjects(JJ['term'],Literal(term)) if str(d).startswith('urn:judge-jev:definition:phase-e/shared/')]
 assert len(nodes)==1,(term,nodes)
 d=nodes[0];lookups.append({'term':term,'iri':str(d),'text':str(g.value(d,JJ.text))})
 for t in g.triples((d,None,None)):
  if t[1]!=JJ.attachedTo:providers.add(t)
 a=URIRef('urn:judge-jev:attachment:beads-cache/NFR-BDC-1101/branch-scopes/provider/'+str(len(lookups)))
 own.add((a,RDF.type,JJ.Attachment));own.add((a,JJ.record,R));own.add((a,JJ.definition,d))
new=[('cached /v0 read operations',"The cached read operations of REQ-BDC-1106: context, issues list, issues get, ready list, ready count, blocked list, dependencies blocking, issue related and dependencies list."),('cached /v0 write operations',"The cached write operations of REQ-BDC-1106: issues create, issues batch create, issues update (including claim), issues claim, issues claim next, issues release, issues heartbeat, issues batch close, issues close, issues reopen, issues delete, dependencies add, dependencies remove and issues add comment.")]
for i,(term,meaning) in enumerate(new):
 d=URIRef('urn:judge-jev:definition:beads-cache/NFR-BDC-1101/branch-scopes/'+str(i));a=URIRef('urn:judge-jev:attachment:beads-cache/NFR-BDC-1101/branch-scopes/own/'+str(i))
 for t in [(d,RDF.type,JJ.Definition),(d,JJ['term'],Literal(term)),(d,JJ.text,Literal(meaning)),(d,JJ.source,Literal('docs/plans/phase-e/record-briefs.json')),(a,RDF.type,JJ.Attachment),(a,JJ.record,R),(a,JJ.definition,d)]:own.add(t)
 own.bind('jj',JJ)
providers.bind('jj',JJ);own.serialize(W/'definitions.ttl',format='turtle');providers.serialize(W/'providers.ttl',format='turtle')
(W/'concern-check.json').write_text(json.dumps({'concern':x['concern'],'statement_limit':2,'source_obligations':2,'per_statement':[{'statement':i+1,'duty':s,'serves_concern':True} for i,s in enumerate(statements)],'mixed_concerns':False,'result':'clear'},indent=2)+'\n')
briefs=json.loads(Path('docs/plans/phase-e/record-briefs.json').read_text());cached=next(b for b in briefs if b['record_id']=='REQ-BDC-1106')
(W/'source-evidence.json').write_text(json.dumps({'input':x,'cached_operations_source':cached,'definitions_reused':lookups,'fresh_authoring':True,'render_count':1,'edits_after_quality':0,'anchor_lock_status':'New source anchors may be pending; no lock assertion'},indent=2)+'\n')
print('Wrote two source-faithful NFR duties and own/provider terms')
