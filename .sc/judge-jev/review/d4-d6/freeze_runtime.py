# /// script
# dependencies = ["rdflib"]
# ///
"""Freeze the owner's v0.7.1 rewrite, without altering other consumers."""
import hashlib
import json
from pathlib import Path
from rdflib import Graph, Namespace, RDF, URIRef

ROOT = Path(__file__).resolve().parents[4]
P = ROOT / '.sc/judge-jev'
W = P / 'review/d4-d6'
JJ = Namespace('urn:judge-jev:ontology#')
IDS = ['REQ-BDC-1101', 'ADR-BDC-1101']


def read(path):
    return json.loads(Path(path).read_text())


def write(path, obj):
    Path(path).write_text(json.dumps(obj, indent=2) + '\n')


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def contexts(g, ids):
    result = {}
    for rid in ids:
        attachments = set(g.subjects(JJ.record, URIRef('urn:raptor:repo:beads-cache#' + rid)))
        nodes = set()
        for a in attachments:
            nodes.update(g.objects(a, JJ.definition))
            nodes.update(g.subjects(JJ.attachedTo, a))
        result[rid] = sorted([{'term': str(g.value(d, JJ['term'])), 'text': str(g.value(d, JJ.text))}
                              for d in nodes], key=lambda x: (x['term'], x['text']))
    return result


old = read(P / 'review/final-index-33-v2.json')
new_path = P / 'review/final-index-33-v3.json'
new = read(new_path)
a = {r['id']: r for r in old['requirements'] + old['decisions']}
b = {r['id']: r for r in new['requirements'] + new['decisions']}
assert len(b) == 33 and not new['diagnostics']['issues']
assert sorted(r for r in a if a[r] != b[r]) == sorted(IDS)
g = Graph().parse(P / 'review/final-definitions-33-v3.ttl')
before = contexts(g, b)
for node in list(g.subjects(RDF.type, JJ.Attachment)):
    if any(str(r).rsplit('#', 1)[-1] in IDS for r in g.objects(node, JJ.record)):
        g.remove((node, None, None))
        g.remove((None, JJ.attachedTo, node))
selected = []
briefs = {r['record_id']: r for r in read(ROOT / 'docs/plans/phase-e/record-briefs.json')}
for rid in IDS:
    author = P / 'author' / rid / 'rewrite-runtime-071'
    ready = read(author / 'quality-ready.json')
    inp = read(author / 'input.json')
    assert inp == {**briefs[rid], 'raptor': inp['raptor']}, rid
    gate = next(r for r in read(ROOT / ready['gate'])['data']['records'] if r['id'] == rid)
    assert gate['pass'] and gate['verdicts'] == ['yes'] * 3 and not gate['borderline']
    assert sha(ROOT / ready['file']) == ready['sha256']
    own = Graph().parse(author / 'definitions.ttl')
    for triple in own:
        g.add(triple)
    private = Graph()
    for path in ready['definitions']:
        private.parse(ROOT / path)
    private_index = read(ROOT / ready['index'])
    assert next(r for r in private_index['requirements'] + private_index['decisions'] if r['id'] == rid) == b[rid]
    selected.append({**ready, 'private_context': contexts(private, [rid])[rid]})
for d in list(g.subjects(RDF.type, JJ.Definition)):
    if not list(g.objects(d, JJ.attachedTo)) and not list(g.subjects(JJ.definition, d)):
        g.remove((d, None, None))
after = contexts(g, b)
for rid in b:
    if rid not in IDS:
        assert before[rid] == after[rid], rid
for r in selected:
    assert r['private_context'] == after[r['record_id']], r['record_id']
graph_path = P / 'review/final-definitions-33-v4.ttl'
g.serialize(graph_path, format='turtle')
(P / 'definitions.ttl').write_bytes(graph_path.read_bytes())
export_path = P / 'review/final-definitions-by-record-33-v4.json'
write(export_path, {'graph': str(graph_path.relative_to(ROOT)), 'sha256': sha(graph_path),
                    'by_record': after, 'changed_consumers': IDS,
                    'other_31_term_text_contexts_identical': True,
                    'new_private_contexts_identical': IDS})
freeze = {'index': str(new_path.relative_to(ROOT)), 'index_sha256': sha(new_path),
          'definitions': str(graph_path.relative_to(ROOT)), 'definitions_sha256': sha(graph_path),
          'definition_export': str(export_path.relative_to(ROOT)), 'record_count': 33,
          'normative_object_changes_from_index_v2': IDS,
          'other_31_objects_and_contexts_identical': True,
          'runtime_baseline': 'sc-runtime v0.7.1 clean install; generation records exact commit in E0.1',
          'held_record': {'id': 'REQ-BDC-1111', 'decision_bead': 'bdc-49h.16', 'status': 'held; unchanged; no acceptance'},
          'phase_accepted': False}
write(W / 'runtime-freeze.json', freeze)
write(P / 'review/final-freeze.json', freeze)
write(W / 'selected-runtime-rewrites.json', selected)
print('Frozen v0.7.1 candidates; other31 objects and definition contexts unchanged.')
