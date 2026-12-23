# /// script
# dependencies = ["rdflib"]
# ///
"""Freeze the seven owner-authorized post-R3 rewrites without rejudging peers."""
import hashlib
import json
from pathlib import Path
from rdflib import Graph, Namespace, RDF

ROOT = Path(__file__).resolve().parents[4]
P = ROOT / '.sc/judge-jev'
W = P / 'review/r3'
IDS = ['ADR-BDC-1104', 'REQ-BDC-1105', 'REQ-BDC-1110', 'REQ-BDC-1111', 'REQ-BDC-1112', 'REQ-BDC-1113', 'REQ-BDC-1122']
JJ = Namespace('urn:judge-jev:ontology#')
REPO = Namespace('urn:raptor:repo:beads-cache#')

def read(p):
    return json.loads(Path(p).read_text())

def write(p, obj):
    Path(p).write_text(json.dumps(obj, indent=2) + '\n')

def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()

def contexts(g, ids):
    result = {}
    for rid in ids:
        nodes = set()
        for a in g.subjects(JJ.record, REPO[rid]):
            nodes.update(g.objects(a, JJ.definition))
            nodes.update(g.subjects(JJ.attachedTo, a))
        result[rid] = sorted({(str(g.value(d, JJ['term'])), str(g.value(d, JJ.text))) for d in nodes})
    return result

previous = read(P / 'review/final-freeze.json')
write(W / 'previous-freeze.json', previous)
write(W / 'previous-quality-summary.json', read(P / 'review/final-quality-summary.json'))
old = read(ROOT / previous['index'])
new_path = W / 'index-v2.json'
new = read(new_path)
assert not new['diagnostics']['issues']
objects = lambda x: {r['id']: r for r in x['requirements'] + x['decisions']}
old_objects, new_objects = objects(old), objects(new)
assert len(new_objects) == 33
assert sorted(r for r in old_objects if old_objects[r] != new_objects[r]) == IDS

g = Graph().parse(ROOT / previous['definitions'])
old_contexts = contexts(g, old_objects)
for rid in IDS:
    for a in list(g.subjects(JJ.record, REPO[rid])):
        g.remove((a, None, None))
        g.remove((None, JJ.attachedTo, a))

selected = []
for rid in IDS:
    a = P / 'author' / rid / ('rewrite-r3-v2' if rid == 'REQ-BDC-1105' else 'rewrite-r3')
    ready = read(a / 'quality-ready.json')
    assert ready['record_id'] == rid
    assert ready['sha256'] == sha(ROOT / ready['file'])
    idx = read(ROOT / ready['index'])
    assert objects(idx)[rid] == new_objects[rid]
    gate = next(x for x in read(ROOT / ready['gate'])['data']['records'] if x['id'] == rid)
    assert gate['pass'] and gate['verdicts'].count('yes') >= 2 and gate['comparable']
    assert len(ready['raw_results']) == 3
    actual = []
    for path in ready['raw_results']:
        raw = read(ROOT / path)
        assert raw['success'] and raw['data']['dry_run'] is False
        actual.append(next(r for r in raw['data']['results'] if r['record']['id'] == rid))
    signature = lambda r: (r['tree']['sha256'], r['definitions'], r['record'])
    assert all(signature(r) == signature(actual[0]) for r in actual)
    private = Graph()
    paths = ready['definitions']
    if isinstance(paths, str): paths = [paths]
    for path in paths: private.parse(ROOT / path)
    own = Graph().parse(a / 'definitions.ttl')
    for triple in own: g.add(triple)
    selected.append({**ready, 'private_context': contexts(private, [rid])[rid],
                     'selected_request_definition_references': actual[0]['definitions']})

for d in list(g.subjects(RDF.type, JJ.Definition)):
    if not list(g.objects(d, JJ.attachedTo)) and not list(g.subjects(JJ.definition, d)):
        g.remove((d, None, None))
new_contexts = contexts(g, new_objects)
for rid in new_objects:
    if rid not in IDS: assert old_contexts[rid] == new_contexts[rid], rid
for r in selected: assert r['private_context'] == new_contexts[r['record_id']], r['record_id']
graph = W / 'definitions-v2.ttl'
g.serialize(graph, format='turtle')
(P / 'definitions.ttl').write_bytes(graph.read_bytes())
export = W / 'definitions-by-record.json'
write(export, {'by_record': new_contexts, 'changed_consumers': IDS, 'unchanged_contexts': 26})
freeze = {'index': str(new_path.relative_to(ROOT)), 'index_sha256': sha(new_path),
          'definitions': str(graph.relative_to(ROOT)), 'definitions_sha256': sha(graph),
          'definition_export': str(export.relative_to(ROOT)), 'record_count': 33,
          'normative_object_changes_from_previous_index': IDS,
          'unchanged_objects_and_contexts': 26, 'private_final_contexts_identical': True,
          'held_record': None, 'phase_accepted': False,
          'source_commit': '3f773b1', 'anchor_013': 'owner-locked v2'}
if not (W / 'freeze-v1.json').exists():
    (W / 'freeze-v1.json').write_bytes((W / 'freeze.json').read_bytes())
write(W / 'freeze.json', freeze)
write(W / 'selected-rewrites.json', selected)
print('Seven final objects frozen; 26 peer objects and contexts unchanged.')
