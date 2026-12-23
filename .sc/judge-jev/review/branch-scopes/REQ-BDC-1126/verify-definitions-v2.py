# /// script
# dependencies = ["rdflib"]
# ///
import json
from pathlib import Path
from rdflib import Graph,Namespace,RDF
b=Path('.sc/judge-jev/review/branch-scopes');g=Graph().parse(b/'definitions-v2.ttl');jj=Namespace('urn:judge-jev:ontology#');actual={}
for a in g.subjects(RDF.type,jj.Attachment):
 r=g.value(a,jj.record);ds=set(g.objects(a,jj.definition))|set(g.subjects(jj.attachedTo,a))
 if r is None:continue
 rid=str(r).split('#')[-1]
 for d in ds:actual.setdefault(rid,set()).add((str(g.value(d,jj['term'])),str(g.value(d,jj.text))))
expected=json.load(open(b/'definitions-by-record-v2.json'))['by_record'];assert {r:set(map(tuple,v)) for r,v in expected.items()}==actual
u={}
for r,ds in expected.items():
 for t,d in ds:u.setdefault((t,d),[]).append(r)
result={'ttl_matches_export':True,'record_contexts':len(actual),'unique_term_bodies':len(u),'attachment_pairs':sum(map(len,actual.values()))}
(b/'REQ-BDC-1126/definitions-v2-verification.json').write_text(json.dumps(result,indent=2)+'\n');print(result)
for i,((t,d),rs) in enumerate(list(u.items())[:75]):print(i,repr(t),d,'RECORDS',','.join(rs))
