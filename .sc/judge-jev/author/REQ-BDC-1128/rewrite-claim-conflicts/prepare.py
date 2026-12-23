from pathlib import Path
import json
from rdflib import Graph,Namespace,RDF,URIRef,Literal
w=Path('.sc/judge-jev/author/REQ-BDC-1128/rewrite-claim-conflicts')
x=json.loads((w/'input.json').read_text());f=Path(x['file']);assert f.exists()
s=(Path(x['template_draft']).read_text());assert '## REQ-BDC-1128:' in s
statements=[
'The cache MUST record each claim conflict with base equal to the issue row the local claim was made on, ours equal to the local claimed row, and theirs equal to bd’s current issue row.',
'Until a claim conflict is resolved, the local issue row MUST retain the local claim’s assignee and status.',
'When a conflict hook job is configured, recording a claim conflict MUST run that job as specified by REQ-BDC-1113.',
'For each claim conflict, the cache MUST set the claim’s outbox entry to state `conflict`.'
]
s=s.replace('### Requirement Statement','### Requirement Statement\n\n**MUST statements:**\n\n'+'\n'.join('- '+t for t in statements))
s=s.replace('### Rationale','### Rationale\n\nA queued claim refused while bd still holds the issue is a full conflict: its local claim remains visible while its stored versions support resolution. Claim conflicts use the conflict storage of REQ-BDC-1112. Hook execution follows REQ-BDC-1113, including running no hook when none is configured; no notification is promised without a configured hook. REQ-BDC-1109 governs not sending the refused entry again; REQ-BDC-1122 governs resolution. These are separate duties of those records, not additional obligations here. ANC-012 and ANC-014 and the owner’s 2026-12-23 approval supply this concern.')
s=s.replace('### Success Criteria','### Success Criteria\n\n- Drive delivery with already_claimed, not_claimable and failed-precondition responses while the issue still exists in bd; each produces a stored claim conflict containing the specified three rows.\n- Before explicit resolution, inspect the local row and observe the local claim’s assignee and status.\n- With a configured hook, a controlled invoker observes the REQ-BDC-1113 call when the claim conflict is recorded; with no configured hook, it observes no call.\n- Inspect the claim’s outbox entry after refusal and observe state `conflict`.\n- Drive a 404 response for an absent issue and observe that it is outside the claim-conflict category.')
# record already written; preserve it
jj=Namespace('urn:judge-jev:ontology#');g=Graph().parse('.sc/judge-jev/review/claim-conflicts/authorized-providers.ttl');own=Graph();own.bind('jj',jj);record=URIRef('urn:raptor:repo:beads-cache#REQ-BDC-1128')
terms=['cache','bd','base','ours','theirs','conflict','outbox entry','conflict hook job'];chosen=[]
for term in terms:
 ds=list(g.subjects(jj['term'],Literal(term)));assert len(ds)==1,(term,ds)
 d=ds[0];a=URIRef('urn:judge-jev:attachment:beads-cache/REQ-BDC-1128/claim-conflicts/'+str(len(chosen)))
 own.add((a,RDF.type,jj.Attachment));own.add((a,jj.definition,d));own.add((a,jj.record,record));chosen.append({'term':term,'iri':str(d),'text':str(g.value(d,jj.text)),'provider':'.sc/judge-jev/review/claim-conflicts/authorized-providers.ttl'})
d=URIRef('urn:judge-jev:definition:beads-cache/REQ-BDC-1128/claim-conflicts/claim-conflict');a=URIRef('urn:judge-jev:attachment:beads-cache/REQ-BDC-1128/claim-conflicts/claim-conflict')
text='A queued claim that bd refuses with already_claimed, not_claimable or a failed precondition while the issue still exists in bd. A 404 refusal because the issue is absent is not a claim conflict.'
for t in [(d,RDF.type,jj.Definition),(d,jj['term'],Literal('claim conflict')),(d,jj.text,Literal(text)),(d,jj.source,Literal(str(w/'input.json'))),(d,jj.attachedTo,a),(a,RDF.type,jj.Attachment),(a,jj.record,record)]:own.add(t)
own.serialize(w/'record.definitions.ttl',format='turtle');chosen.append({'term':'claim conflict','iri':str(d),'text':text,'provider':str(w/'record.definitions.ttl')})
(w/'definition-identities.json').write_text(json.dumps(chosen,indent=2)+'\n')
(w/'concern-check.json').write_text(json.dumps({'concern':x['concern'],'source':x['source'],'statements':[{'statement':i+1,'text':t,'same_concern':True,'duty':d} for i,(t,d) in enumerate(zip(statements,['store conflict rows','preserve local claim','run configured conflict hook','mark outbox conflict']))],'count':4,'omitted_duties':[],'combined_independent_duties':[]},indent=2)+'\n')
