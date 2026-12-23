import json
from pathlib import Path
from rdflib import Graph, Namespace, RDF, Literal, URIRef
W=Path('.sc/judge-jev/author/REQ-BDC-1111/rewrite-branch-scopes'); rid='REQ-BDC-1111'
b=json.loads((W/'input.json').read_text()); f=Path(b['file']); assert not f.exists()
statements=[
"A pull MUST store every bead returned by a registered scope’s queries on that scope’s Dolt branch and every bead in its offline read closure.",
"The cache MUST retain a bead stored for a registered scope while that scope remains registered, even after its queries stop returning the bead, unless bd reports the bead deleted.",
"When bd reports a bead deleted, the cache MUST remove that bead unless it has a pending outbox entry or an open conflict.",
"While a bead has a pending outbox entry or an open conflict, the cache MUST retain that bead.",
]
text=(W/'template-draft.md').read_text()
text=text.replace('### Requirement Statement','### Requirement Statement\n\n**MUST statements:**\n\n'+'\n'.join('- '+s for s in statements))
text=text.replace('### Rationale','### Rationale\n\nRegistered scopes retain their acquired rows after query membership changes, so closing a bead does not lose it from the cache. Reported deletion and pending work have distinct retention rules.')
criteria=[
"A pull on a registered scope’s Dolt branch stores each query-returned bead and its transitive blockers, ancestors and waits-for gate children.",
"After bd closes a stored bead and the scope’s queries stop returning it, the bead remains stored with its closed state while the scope stays registered.",
"A bead bd reports deleted is removed when it has no pending outbox entry and no open conflict.",
"A reported-deleted bead with pending work remains stored until bd confirms its write or its conflict is resolved.",
]
text=text.replace('### Success Criteria','### Success Criteria\n\n**Acceptance Criteria:**\n\n'+'\n'.join('- [ ] '+s for s in criteria))
f.write_text(text.rstrip()+'\n')
J=Namespace('urn:judge-jev:ontology#');R=Namespace('urn:raptor:repo:beads-cache#')
freeze=json.load(open('.sc/judge-jev/review/final-freeze.json'));g=Graph().parse(freeze['definitions'])
providers=Graph();own=Graph(); own.bind('jj',J);providers.bind('jj',J)
old_terms={}
for a in g.subjects(J.record,R[rid]):
 for d in set(g.objects(a,J.definition))|set(g.subjects(J.attachedTo,a)):
  old_terms[str(g.value(d,J['term']))]=d
use=['bead','cache','bd','outbox entry','conflict','ready and blocked answers','pull','pending outbox entry','open conflict']
for i,term in enumerate(use):
 d=old_terms[term]
 for t in g.triples((d,None,None)):
  if t[1]!=J.attachedTo:providers.add(t)
 a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes/provider/{i}')
 own.add((a,RDF.type,J.Attachment)); own.add((a,J.record,R[rid]));own.add((a,J.definition,d))
new={
'registered scope':"A named set of bd queries for one Dolt database and Dolt branch, registered with the cache.",
'Dolt branch':"The Dolt database branch selected for a registered scope’s queries.",
'offline read closure':"The beads needed transitively to compute the ready and blocked answers for a bead returned by a registered scope’s queries without contacting bd: blockers, ancestors and waits-for gate children.",
}
for i,(term,meaning) in enumerate(new.items()):
 d=URIRef(f'urn:judge-jev:definition:beads-cache/{rid}/branch-scopes/{i}');a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/branch-scopes/own/{i}')
 own.add((d,RDF.type,J.Definition));own.add((d,J['term'],Literal(term)));own.add((d,J.text,Literal(meaning)));own.add((d,J.source,Literal('docs/plans/phase-e/record-briefs.json')));own.add((d,J.attachedTo,a));own.add((a,RDF.type,J.Attachment));own.add((a,J.record,R[rid]))
own.serialize(W/'definitions.ttl',format='turtle');providers.serialize(W/'providers.ttl',format='turtle')
check={'record_id':rid,'outcome':'source-valid','source_commit':'1b6fffa','statement_limit':4,'statement_count':4,'concern':'Which beads the cache stores','source_duties':[{'statement':i+1,'text':s,'within_concern':True} for i,s in enumerate(statements)],'source_coverage':{'1':'S1 stores returned set and offline closure on the registered branch','2':'S2 retains acquired beads through query omission while registered; source3 supplies explicit deletion exception','3':'S3 removes reported-deleted beads except pending or open conflict','4':'S4 retention holds while either pending entry (awaiting bd confirmation) or open conflict (unresolved) exists. Completion conditions use the existing exact term definitions, not hidden actions.'},'record_edits_after_quality':0,'render_count':1}
(W/'concern-check.json').write_text(json.dumps(check,indent=2)+'\n')
print('Wrote fresh four-statement record and private term context')
