import json
from pathlib import Path
from rdflib import Graph,Namespace,RDF
W=Path('.sc/judge-jev/author/REQ-BDC-1110/rewrite-r3'); inp=json.loads((W/'input.json').read_text()); f=Path(inp['file']); assert not f.exists()
draft=Path(inp['template_draft']).read_text()
for key,label in [('status','Status'),('version','Version'),('created','Created'),('last_updated','Last Updated'),('owner','Owner')]:
 assert f'**{label}:** {inp["vars"][key]}' in draft
assert f'## {inp["record_id"]}:' in draft
statements=["Each issue created locally MUST receive an id minted with bd's algorithm.","A locally minted id MUST NOT change after bd has accepted its create.","If bd refuses a create because it already holds that id, the cache MUST record the create as a conflict."]
body=draft.replace('### Requirement Statement\n','### Requirement Statement\n\n**MUST:**\n\n'+''.join('- '+s+'\n' for s in [statements[0],statements[2]])+'\n**MUST NOT:**\n\n- '+statements[1]+'\n')
body=body.replace('### Rationale\n',"### Rationale\n\nLocally created issues use bd's identifier algorithm. Acceptance of the create fixes the identifier; an identifier already held by bd is handled as a conflict.\n")
body=body.replace('### Success Criteria',"### Success Criteria\n\n**Acceptance Criteria:**\n\n- [ ] A locally created issue receives an identifier produced by bd's algorithm.\n- [ ] An identifier remains unchanged after bd accepts its create.\n- [ ] A create refused because bd already holds its identifier is recorded as a conflict.")
f.write_text(body+'\n')
(W/'source-concern-check.json').write_text(json.dumps({'record_id':inp['record_id'],'concern':inp['concern'],'statement_limit':3,'statements':[{'text':s,'same_concern':True,'source_obligation':i+1} for i,s in enumerate(statements)],'render_count':1,'edits_after_initial_write':0},indent=2)+'\n')
J=Namespace('urn:judge-jev:ontology#');rec=Namespace('urn:raptor:repo:beads-cache#')[inp['record_id']];g=Graph().parse('.sc/judge-jev/review/final-definitions-33-v6.ttl');own=Graph()
attachments=set(g.subjects(J.record,rec)); defs=set()
for a in attachments:
 for t in g.triples((a,None,None)): own.add(t)
 for d in g.subjects(J.attachedTo,a):
  own.add((d,J.attachedTo,a));defs.add(d)
 for d in g.objects(a,J.definition): defs.add(d)
for d in defs:
 if str(d).startswith('urn:judge-jev:definition:phase-e/REQ-BDC-1110/'):
  for t in g.triples((d,None,None)): own.add(t)
  g.remove((d,None,None))
for a in attachments:
 g.remove((a,None,None));g.remove((None,J.attachedTo,a))
for prefix,ns in g.namespaces():own.bind(prefix,ns)
own.serialize(W/'definitions.ttl',format='turtle');g.serialize(W/'providers.ttl',format='turtle')
print(f)
