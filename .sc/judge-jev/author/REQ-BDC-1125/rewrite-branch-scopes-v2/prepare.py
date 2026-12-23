# /// script
# dependencies = ["rdflib"]
# ///
import json
from pathlib import Path
from rdflib import Graph,Namespace,RDF,URIRef,Literal
w=Path('.sc/judge-jev/author/REQ-BDC-1125/rewrite-branch-scopes-v2');b=json.loads((w/'input.json').read_text());f=Path(b['file']);assert not f.exists();draft=(w/'template-draft.md').read_text()
for k,v in b['vars'].items():assert ('## '+v+':' if k=='id' else str(v)) in draft
statements=["`bdc` MUST provide the bd-compatible command set with bd 1.4.2's arguments.","For each command in the bd-compatible command set with arguments the target supports, `bdc` MUST send bd 1.4.2's `/v0` HTTP messages to the configured base URL using the selected Dolt branch.","For an argument requiring a capability token absent from the target context, `bdc` MUST refuse the command with bd 1.4.2's client message before sending the command's operation request.","For each command in the bd-compatible command set, `bdc`'s `--json` output MUST equal bd 1.4.2's `--json` output for the same state."]
duties=['Provide specified commands and bd arguments','Emit target-supported command messages to configured URL and branch','Refuse unsupported capability arguments with bd message before operation request','Emit equivalent same-state JSON output']
checks=[{'statement':i+1,'duty':d,'concern':b['concern'],'serves_named_concern':True} for i,d in enumerate(duties)];assert len(statements)<=b['statement_limit']==4
(w/'concern-check.json').write_text(json.dumps({'statement_limit':4,'obligations':checks,'owner_clarification':'454b920 / 01MAGRAN9056Y24128VSTE6BZV: context discovery permitted; unsupported command operation request forbidden'},indent=2)+'\n')
draft=draft.replace('### Requirement Statement','### Requirement Statement\n\n**MUST statements:**\n\n'+'\n'.join('- '+s for s in statements))
rationale="The owner requires the bdc client to be interchangeable with bd against the daemon or a bd serve host. The target's context controls which capability-dependent arguments it supports. GET /v0/beads/context capability discovery is permitted before refusal; an unsupported command's operation request is not. The same command interface, HTTP messages and JSON results preserve bd compatibility on the repository-selected branch."
draft=draft.replace('### Rationale','### Rationale\n\n'+rationale)
criteria=["Enumerate the bd-compatible command set and compare its arguments with bd 1.4.2, including create --file and ready/update --claim.","For each listed command with arguments supported by the target, compare outbound HTTP messages with bd 1.4.2 using the same inputs against a configured daemon URL and bd serve host URL, with the branch selected in .beads/.","Supply target contexts with a required argument capability absent and observe bd's refusal message without that command's operation request. Permit GET /v0/beads/context discovery before refusal. Repeat with the token present to distinguish target-supported arguments.","For each listed command, compare bdc --json output with bd 1.4.2 --json output for the same state."]
draft=draft.replace('### Success Criteria','### Success Criteria\n\n**Acceptance Criteria:**\n\n'+'\n'.join('- [ ] '+s for s in criteria));f.write_text(draft.rstrip()+'\n')
j=Namespace('urn:judge-jev:ontology#');repo=Namespace('urn:raptor:repo:beads-cache#');g=Graph().parse('.sc/judge-jev/review/branch-scopes/definitions-v2.ttl');providers=Graph();own=Graph()
terms={str(g.value(d,j['term'])):d for d in g.subjects(RDF.type,j.Definition)}
reused=['bdc','bd','/v0','bd serve','--json','bd-compatible command set','configured base URL','selected Dolt branch','capability token']
for i,t in enumerate(reused):
 d=terms[t]
 for triple in g.triples((d,None,None)):
  if triple[1]!=j.attachedTo:providers.add(triple)
 a=URIRef('urn:judge-jev:attachment:beads-cache/REQ-BDC-1125/branch-scopes-v2/provider/'+str(i));own.add((a,RDF.type,j.Attachment));own.add((a,j.record,repo['REQ-BDC-1125']));own.add((a,j.definition,d))
new={'target':'The destination at the configured base URL, which may be the daemon or a bd serve host.','target context':'The capabilities advertised by the target in its GET /v0/beads/context response.',"command's operation request":"The /v0 HTTP request that executes the command, excluding the GET /v0/beads/context capability handshake, which is permitted before refusing an unsupported argument."}
for i,(term,text) in enumerate(new.items()):
 d=URIRef('urn:judge-jev:definition:beads-cache/REQ-BDC-1125/branch-scopes-v2/'+str(i));a=URIRef('urn:judge-jev:attachment:beads-cache/REQ-BDC-1125/branch-scopes-v2/own/'+str(i));own.add((d,RDF.type,j.Definition));own.add((d,j['term'],Literal(term)));own.add((d,j.text,Literal(text)));own.add((d,j.source,Literal(str(w/'input.json'))));own.add((d,j.attachedTo,a));own.add((a,RDF.type,j.Attachment));own.add((a,j.record,repo['REQ-BDC-1125']))
own.serialize(w/'definitions.ttl',format='turtle');providers.serialize(w/'providers.ttl',format='turtle')
(w/'source-check.json').write_text(json.dumps({'source':b['source'],'architect_notes':b['architect_notes'],'statement_coverage':checks,'reused_terms':reused,'own_terms':new,'commands_preserved_in':'Existing attached bd-compatible command set provider, unchanged','owner_clarification':'454b920 / 01MAGRAN9056Y24128VSTE6BZV','cross_review':'Deferred to final V3 corpus; no acceptance claim'},indent=2)+'\n');print('Prepared source-only four-duty record and private filtered definitions')
