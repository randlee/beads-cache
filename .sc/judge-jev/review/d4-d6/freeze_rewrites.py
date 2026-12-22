# /// script
# dependencies = ["rdflib"]
# ///
"""Freeze owner-authorized D4/D6 rewrites; verify unchanged peer contexts."""
import hashlib
import json
from pathlib import Path
from rdflib import Graph, Namespace, RDF

ROOT = Path(__file__).resolve().parents[4]
P = ROOT / '.sc/judge-jev'
W = P / 'review/d4-d6'
IDS = ['REQ-BDC-1113', 'REQ-BDC-1120', 'ADR-BDC-1107', 'REQ-BDC-1115',
       'ADR-BDC-1101', 'REQ-BDC-1103', 'ADR-BDC-1105', 'REQ-BDC-1123']
JJ = Namespace('urn:judge-jev:ontology#')


def read(path):
    return json.loads(Path(path).read_text())


def write(path, obj):
    Path(path).write_text(json.dumps(obj, indent=2) + '\n')


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def contexts(g, ids):
    result = {}
    for rid in ids:
        attachments = set(g.subjects(JJ.record, Namespace('urn:raptor:repo:beads-cache#')[rid]))
        nodes = set()
        for a in attachments:
            nodes.update(g.objects(a, JJ.definition))
            nodes.update(g.subjects(JJ.attachedTo, a))
        result[rid] = sorted([
            {'term': str(g.value(d, JJ['term'])), 'text': str(g.value(d, JJ.text))}
            for d in nodes], key=lambda x: (x['term'], x['text']))
    return result


old_index = read(P / 'review/final-index-32-v2.json')
new_index_path = P / 'review/final-index-33-v1.json'
new_index = read(new_index_path)
assert not new_index['diagnostics']['issues']
old_records = {r['id']: r for r in old_index['requirements'] + old_index['decisions']}
new_records = {r['id']: r for r in new_index['requirements'] + new_index['decisions']}
assert len(new_records) == 33
assert sorted(r for r in old_records if old_records[r] != new_records[r]) == sorted(set(IDS) - {'REQ-BDC-1123'})
assert set(new_records) - set(old_records) == {'REQ-BDC-1123'}

g = Graph().parse(P / 'review/final-definitions-32-v3.ttl')
old_contexts = contexts(g, list(old_records))
for a in list(g.subjects(RDF.type, JJ.Attachment)):
    if any(str(r).rsplit('#', 1)[-1] in IDS for r in g.objects(a, JJ.record)):
        g.remove((a, None, None))
        g.remove((None, JJ.attachedTo, a))

selected = []
briefs = {b['record_id']: b for b in read(ROOT / 'docs/plans/phase-e/record-briefs.json')}
for rid in IDS:
    subdir = ('rewrite-list-page' if rid == 'REQ-BDC-1115' else
              'rewrite-d4-d6' if rid in IDS[:3] else
              'rewrite-owner-design-corrected' if rid == 'REQ-BDC-1123' else 'rewrite-owner-design')
    author = P / 'author' / rid / subdir
    ready = read(author / 'quality-ready.json')
    assert ready['record_id'] == rid
    author_input = read(author / 'input.json')
    expected_input = {**briefs[rid], 'raptor': author_input['raptor']}
    assert author_input == expected_input, rid
    private_index = read(ROOT / ready['index'])
    private_record = next(r for r in private_index['requirements'] + private_index['decisions'] if r['id'] == rid)
    assert private_record == new_records[rid], rid
    gate_path = ROOT / ready['gate']
    gate = next(x for x in read(gate_path)['data']['records'] if x['id'] == rid)
    assert gate['pass'] and gate['verdicts'] == ['yes'] * 3 and not gate['borderline']
    assert gate['comparable']
    private = Graph()
    for path in ready['definitions']:
        private.parse(ROOT / path)
    own = Graph().parse(author / 'definitions.ttl')
    for t in own:
        g.add(t)
    assert sha(ROOT / ready['file']) == ready['sha256']
    selected.append({**ready, 'private_context': contexts(private, [rid])[rid]})

for d in list(g.subjects(RDF.type, JJ.Definition)):
    if not list(g.objects(d, JJ.attachedTo)) and not list(g.subjects(JJ.definition, d)):
        g.remove((d, None, None))
new_contexts = contexts(g, list(new_records))
for rid in old_records:
    if rid not in IDS:
        assert old_contexts[rid] == new_contexts[rid], rid
for r in selected:
    assert r['private_context'] == new_contexts[r['record_id']], r['record_id']

g.bind('jj', JJ)
graph_path = P / 'review/final-definitions-33-v1.ttl'
g.serialize(graph_path, format='turtle')
(P / 'definitions.ttl').write_bytes(graph_path.read_bytes())
export_path = P / 'review/final-definitions-by-record-33-v1.json'
write(export_path, {'graph': str(graph_path.relative_to(ROOT)), 'sha256': sha(graph_path),
                    'by_record': new_contexts, 'changed_consumers': IDS,
                    'unchanged_peer_contexts_verified': 25,
                    'private_final_contexts_identical': True})
freeze = {'index': str(new_index_path.relative_to(ROOT)), 'index_sha256': sha(new_index_path),
          'definitions': str(graph_path.relative_to(ROOT)), 'definitions_sha256': sha(graph_path),
          'definition_export': str(export_path.relative_to(ROOT)), 'record_count': 33,
          'normative_object_changes_from_index_v2': IDS,
          'unchanged_record_objects_verified': 25, 'unchanged_peer_contexts_verified': 25,
          'private_final_contexts_identical': True,
          'held_record': {'id': 'REQ-BDC-1111', 'decision_bead': 'bdc-49h.16',
                          'status': 'held by owner; no rewrite or final acceptance'},
          'phase_accepted': False}
write(W / 'final-freeze.json', freeze)
write(P / 'review/final-freeze.json', freeze)
write(W / 'selected-rewrites.json', selected)
print('Frozen seven rewrites plus one new object; 25 peer objects and term/text contexts unchanged.')
