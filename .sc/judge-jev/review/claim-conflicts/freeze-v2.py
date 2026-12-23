# /// script
# dependencies = ["rdflib"]
# ///
"""Verify the lost-claim rewrite corpus and authorized shared context change."""
import hashlib,json
from pathlib import Path
from rdflib import Graph,Namespace,URIRef,RDF
ROOT=Path(__file__).resolve().parents[4];P=ROOT/'.sc/judge-jev';W=P/'review/claim-conflicts'
IDS=['REQ-BDC-1112','REQ-BDC-1123','REQ-BDC-1128']
EXPECTED_CONTEXT=['ADR-BDC-1103','ADR-BDC-1104','ADR-BDC-1107','REQ-BDC-1110','REQ-BDC-1111','REQ-BDC-1113','REQ-BDC-1121','REQ-BDC-1122','REQ-BDC-1124']
JJ=Namespace('urn:judge-jev:ontology#');REPO=Namespace('urn:raptor:repo:beads-cache#')
def read(p):return json.loads(Path(p).read_text())
def write(p,x):Path(p).write_text(json.dumps(x,indent=2)+'\n')
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def objects(x):return {r['id']:r for r in x['requirements']+x['decisions']}
def contexts(g,ids):
 out={}
 for rid in ids:
  ds=set()
  for a in g.subjects(JJ.record,REPO[rid]):ds.update(g.objects(a,JJ.definition));ds.update(g.subjects(JJ.attachedTo,a))
  out[rid]=sorted({(str(g.value(d,JJ['term'])),str(g.value(d,JJ.text))) for d in ds})
 return out
previous=read(W/'previous-freeze.json');old=objects(read(ROOT/previous['index']))
assert objects(read(W/'before-index.json'))==old
index=W/'index-v2.json';imp=read(index);assert not imp['diagnostics']['issues'];new=objects(imp)
assert len(old)==37 and len(new)==38 and set(new)-set(old)=={'REQ-BDC-1128'}
assert sorted(r for r in old if old[r]!=new[r])==['REQ-BDC-1112','REQ-BDC-1123']
g=Graph().parse(ROOT/previous['definitions']);before=contexts(g,old)
# Replace only the owner-authorized shared definition, preserving the established IRI.
ruling=read(W/'definition-ruling.json');d=URIRef(ruling['definition_iri']);authorized=Graph().parse(W/'authorized-providers.ttl')
g.remove((d,None,None))
for t in authorized.triples((d,None,None)):g.add(t)
for rid in IDS:
 for a in list(g.subjects(JJ.record,REPO[rid])):g.remove((a,None,None));g.remove((None,JJ.attachedTo,a))
selected=[]
for rid in IDS:
 folder=P/'author'/rid/('rewrite-claim-conflicts-v2' if rid=='REQ-BDC-1112' else 'rewrite-claim-conflicts');ready_path=folder/'quality-ready.json'
 if not ready_path.exists():ready_path=folder/'ready.json'
 r=read(ready_path)
 r['sha256']=r.get('sha256',r.get('file_sha256'));r['lowest_gating_median']=r.get('lowest_gating_median',r.get('lowest_median'))
 r.setdefault('source',read(folder/'input.json')['source']);r['raw_author_manifest']=str(ready_path.relative_to(ROOT))
 assert r['sha256']==sha(ROOT/r['file']),rid
 assert objects(read(ROOT/r['index']))[rid]==new[rid],rid
 gate=next(a for a in read(ROOT/r['gate'])['data']['records'] if a['id']==rid)
 assert gate['pass'] and gate['comparable'] and not gate['borderline'] and len(r['raw_results'])==3,rid
 rs=[]
 for path in r['raw_results']:
  x=read(ROOT/path);assert x['success'] and x['data']['dry_run'] is False
  rs.append(next(a for a in x['data']['results'] if a['record']['id']==rid))
 sig=lambda a:(a['record'],a['tree']['sha256'],a['definitions'])
 assert sig(rs[0])==sig(rs[1])==sig(rs[2]),rid
 paths=r['definitions']
 if isinstance(paths,str):paths=[paths]+([r['providers']] if r.get('providers') else [])
 r['definitions']=paths;private=Graph()
 for path in paths:private.parse(ROOT/path)
 for a in private.subjects(JJ.record,REPO[rid]):
  for t in private.triples((a,None,None)):g.add(t)
  for node in private.subjects(JJ.attachedTo,a):g.add((node,JJ.attachedTo,a))
 for node in private.subjects(RDF.type,JJ.Definition):
  for t in private.triples((node,None,None)):
   if t[1]!=JJ.attachedTo:g.add(t)
 r['private_context']=contexts(private,[rid])[rid]
 r.update(verdicts=gate['verdicts'],lowest_gating_median=gate['lowest']['median'],borderline=gate['borderline'])
 selected.append(r)
for node in list(g.subjects(RDF.type,JJ.Definition)):
 if not list(g.objects(node,JJ.attachedTo)) and not list(g.subjects(JJ.definition,node)):g.remove((node,None,None))
after=contexts(g,new)
assert sorted(r for r in old if r not in IDS and before[r]!=after[r])==EXPECTED_CONTEXT
assert all(r['private_context']==after[r['record_id']] for r in selected)
assert all(t!='None' and body!='None' for pairs in after.values() for t,body in pairs)
# Shared terms are defined once in the assembled graph.
terms={}
for node in g.subjects(RDF.type,JJ.Definition):terms.setdefault(str(g.value(node,JJ['term'])),[]).append(str(node))
assert all(len(nodes)==1 for nodes in terms.values()),{t:n for t,n in terms.items() if len(n)>1}
graph=W/'definitions-v2.ttl';g.serialize(graph,format='turtle');(P/'definitions.ttl').write_bytes(graph.read_bytes())
write(W/'definitions-by-record-v2.json',{'by_record':after,'context_refresh':EXPECTED_CONTEXT,'unchanged_objects_and_contexts':26})
write(W/'selected-rewrites.json',selected)
f={'index':str(index.relative_to(ROOT)),'index_sha256':sha(index),'definitions':str(graph.relative_to(ROOT)),'definitions_sha256':sha(graph),
 'definition_export':str((W/'definitions-by-record-v2.json').relative_to(ROOT)),'record_count':38,'normative_object_changes_from_previous_index':IDS,
 'context_refresh':EXPECTED_CONTEXT,'unchanged_objects':35,'unchanged_objects_and_contexts':26,'held_record':None,'phase_accepted':False,
 'source_commit':'b226a919','definition_ruling':'01MAH1V235WCZV9F51J16GJG9E','404_and_duty_rulings':['01MAH1WPCM3DB5X0FAPE979EGP','01MAH1Y98HNR6G1QCGJD03YGC9']}
write(W/'freeze.json',f)
print('Frozen38records;3actual3candidates;9unchangedcontextconsumers;26frozengatesretained')
