# /// script
# dependencies = ["rdflib"]
# ///
import json
from pathlib import Path
from rdflib import Graph,Namespace,RDF,URIRef,Literal
w=Path('.sc/judge-jev/author/REQ-BDC-1125/rewrite-branch-scopes')
b=json.loads((w/'input.json').read_text());f=Path(b['file']);assert not f.exists()
draft=(w/'template-draft.md').read_text()
for key,value in b['vars'].items():
 if key=='id':assert '## '+value+':' in draft
 else:assert str(value) in draft
statements=[
'`bdc` MUST provide the bd-compatible command set with bd 1.4.2\'s arguments.',
'For each command in the bd-compatible command set, `bdc` MUST send bd 1.4.2\'s `/v0` HTTP messages to the configured base URL using the selected Dolt branch.',
'For each command in the bd-compatible command set, `bdc`\'s `--json` output MUST equal bd 1.4.2\'s `--json` output for the same state.',
]
checks=[{'statement':i+1,'concern':b['concern'],'duty':d,'serves_named_concern':True} for i,d in enumerate(['Expose the specified compatible command interface','Emit the compatible protocol messages with the specified destination and branch','Emit the compatible JSON output'])]
(w/'concern-check.json').write_text(json.dumps({'statement_limit':3,'obligations':checks,'architect_notes':'Copied scope-retention note is unrelated metadata; it imposes no client duty and is not imported into this record.','commands_preserved_in':'attached definition bd-compatible command set'},indent=2)+'\n')
draft=draft.replace('### Requirement Statement\n','### Requirement Statement\n\n**MUST statements:**\n\n'+'\n'.join('- '+s for s in statements)+'\n')
draft=draft.replace('### Rationale\n','### Rationale\n\nThe owner requires the bdc client to be interchangeable with bd against the daemon or a bd serve host. The same command interface, HTTP messages and JSON results let the configured branch be used through either client.\n')
criteria=[
'Enumerate the bd-compatible command set and compare each command\'s accepted arguments with bd 1.4.2, including create --file and ready/update --claim.',
'For every listed command, compare captured outbound HTTP messages with bd 1.4.2 using the same inputs, a configured daemon URL and a configured bd serve URL, and the branch selected in .beads/.',
'For every listed command, compare bdc --json output with bd 1.4.2 --json output against the same state.',
]
draft=draft.replace('### Success Criteria\n','### Success Criteria\n\n**Acceptance Criteria:**\n\n'+'\n'.join('- [ ] '+s for s in criteria)+'\n')
f.write_text(draft.rstrip()+'\n')
j=Namespace('urn:judge-jev:ontology#');repo=Namespace('urn:raptor:repo:beads-cache#')
freeze=json.load(open('.sc/judge-jev/review/final-freeze.json'));g=Graph().parse(freeze['definitions'])
providers=Graph();own=Graph()
for gg in [providers,own]:gg.bind('jj',j)
terms={str(g.value(d,j['term'])):d for d in g.subjects(RDF.type,j.Definition)}
reused=['bdc','bd','/v0','bd serve','--json']
for i,t in enumerate(reused):
 d=terms[t]
 for triple in g.triples((d,None,None)):
  if triple[1]!=j.attachedTo:providers.add(triple)
 a=URIRef('urn:judge-jev:attachment:beads-cache/REQ-BDC-1125/branch-scopes/provider/'+str(i))
 own.add((a,RDF.type,j.Attachment));own.add((a,j.record,repo['REQ-BDC-1125']));own.add((a,j.definition,d))
new={
'bd-compatible command set':'The bd commands create (including --file), show, list, search, ready (including --claim), blocked, update (including --claim), unclaim, heartbeat, close, reopen, delete, dep add/remove/list, comments add/list and label add/remove/list.',
'configured base URL':'The configured destination URL for bd-compatible commands, pointing to the daemon or a bd serve host.',
'selected Dolt branch':'The Dolt branch selected in the repository\'s .beads/ configuration.',
}
for i,(term,text) in enumerate(new.items()):
 d=URIRef('urn:judge-jev:definition:beads-cache/REQ-BDC-1125/branch-scopes/'+str(i));a=URIRef('urn:judge-jev:attachment:beads-cache/REQ-BDC-1125/branch-scopes/own/'+str(i))
 own.add((d,RDF.type,j.Definition));own.add((d,j['term'],Literal(term)));own.add((d,j.text,Literal(text)));own.add((d,j.source,Literal('docs/plans/phase-e/record-briefs.json')));own.add((d,j.attachedTo,a));own.add((a,RDF.type,j.Attachment));own.add((a,j.record,repo['REQ-BDC-1125']))
own.serialize(w/'definitions.ttl',format='turtle');providers.serialize(w/'providers.ttl',format='turtle')
(w/'source-check.json').write_text(json.dumps({'new_record':'REQ-BDC-1125','source':b['source'],'statement_coverage':checks,'command_definition':new['bd-compatible command set'],'reused_terms':reused,'source_note':'Existing bdc provider describes its executable identity/purpose, without an only restriction; no provider wording is changed.'},indent=2)+'\n')
print('Fresh record and private terms prepared')
