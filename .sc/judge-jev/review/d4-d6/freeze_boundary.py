# /// script
# dependencies = ["rdflib"]
# ///
"""Apply the owner's conflict and Monty rulings; preserve the v1 review snapshot."""
import hashlib
import json
from pathlib import Path
from rdflib import Graph, Namespace, RDF, Literal, URIRef

ROOT = Path(__file__).resolve().parents[4]
P = ROOT / '.sc/judge-jev'
W = P / 'review/d4-d6'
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
        attachments = set(g.subjects(JJ.record, URIRef('urn:raptor:repo:beads-cache#' + rid)))
        nodes = set()
        for a in attachments:
            nodes.update(g.objects(a, JJ.definition))
            nodes.update(g.subjects(JJ.attachedTo, a))
        result[rid] = sorted([{'term': str(g.value(d, JJ['term'])), 'text': str(g.value(d, JJ.text))}
                              for d in nodes], key=lambda x: (x['term'], x['text']))
    return result


old = read(P / 'review/final-index-33-v1.json')
new_path = P / 'review/final-index-33-v2.json'
new = read(new_path)
old_records = {r['id']: r for r in old['requirements'] + old['decisions']}
new_records = {r['id']: r for r in new['requirements'] + new['decisions']}
ids = ['REQ-BDC-1112', 'REQ-BDC-1123']
assert not new['diagnostics']['issues'] and len(new_records) == 33
assert sorted(r for r in old_records if old_records[r] != new_records[r]) == ids
g = Graph().parse(P / 'review/final-definitions-33-v1.ttl')
before = contexts(g, new_records)
for a in list(g.subjects(RDF.type, JJ.Attachment)):
    if any(str(r).rsplit('#', 1)[-1] in ids for r in g.objects(a, JJ.record)):
        g.remove((a, None, None))
        g.remove((None, JJ.attachedTo, a))

selected = []
for rid in ids:
    a = P / 'author' / rid / 'rewrite-conflict-boundary'
    ready = read(a / 'quality-ready.json')
    gate = next(r for r in read(ROOT / ready['gate'])['data']['records'] if r['id'] == rid)
    assert gate['pass'] and gate['verdicts'] == ['yes'] * 3 and not gate['borderline']
    private = Graph()
    for path in ready['definitions']:
        private.parse(ROOT / path)
    own = Graph().parse(a / 'definitions.ttl')
    for triple in own:
        g.add(triple)
    private_index = read(ROOT / ready['index'])
    assert next(r for r in private_index['requirements'] + private_index['decisions'] if r['id'] == rid) == new_records[rid]
    assert sha(ROOT / ready['file']) == ready['sha256']
    selected.append({**ready, 'private_context': contexts(private, [rid])[rid]})

# Use the new req-author definition verbatim, rebinding every former conflict consumer.
own_conflict = Graph().parse(P / 'author/REQ-BDC-1112/rewrite-conflict-boundary/definitions.ttl')
canonical_conflict = next(s for s in own_conflict.subjects(JJ['term'], Literal('conflict')))
monty = URIRef('urn:judge-jev:definition:beads-cache/shared/monty-invoke')
monty_body = ('monty-invoke: the sc-runtime crate that implements the sc-invoke Invoker for job kind monty; '
              'it runs a Python script in-process on Monty, an embedded interpreter written in Rust, '
              'with the job input as the global input, and the script can call only the host functions the host registers.')
g.add((monty, RDF.type, JJ.Definition))
g.add((monty, JJ['term'], Literal('monty-invoke')))
g.add((monty, JJ.text, Literal(monty_body)))
g.add((monty, JJ.source, Literal('sc-runtime v0.7.0 crates/monty-invoke/README.md; owner ruling 01MAFZTYSCJ471ENGW8ME22X6B')))
for term, canonical in [('conflict', canonical_conflict), ('monty-invoke', monty)]:
    for d in list(g.subjects(JJ['term'], Literal(term))):
        if d == canonical:
            continue
        for a in list(g.objects(d, JJ.attachedTo)):
            g.add((canonical, JJ.attachedTo, a))
        for a in list(g.subjects(JJ.definition, d)):
            g.remove((a, JJ.definition, d))
            g.add((a, JJ.definition, canonical))
        g.remove((d, None, None))
for d in list(g.subjects(RDF.type, JJ.Definition)):
    if not list(g.objects(d, JJ.attachedTo)) and not list(g.subjects(JJ.definition, d)):
        g.remove((d, None, None))
after = contexts(g, new_records)
for r in selected:
    assert r['private_context'] == after[r['record_id']], r['record_id']
changed = [rid for rid in new_records if before[rid] != after[rid]]
rerun = sorted(set(changed) - set(ids))
assert 'REQ-BDC-1111' not in rerun
graph_path = P / 'review/final-definitions-33-v2.ttl'
g.bind('jj', JJ)
g.serialize(graph_path, format='turtle')
(P / 'definitions.ttl').write_bytes(graph_path.read_bytes())
export_path = P / 'review/final-definitions-by-record-33-v2.json'
write(export_path, {'graph': str(graph_path.relative_to(ROOT)), 'sha256': sha(graph_path),
                    'by_record': after, 'changed_contexts_from_v1': changed,
                    'quality_context_reverification_required': rerun,
                    'new_private_contexts_identical': ids})
freeze = {'index': str(new_path.relative_to(ROOT)), 'index_sha256': sha(new_path),
          'definitions': str(graph_path.relative_to(ROOT)), 'definitions_sha256': sha(graph_path),
          'definition_export': str(export_path.relative_to(ROOT)), 'record_count': 33,
          'normative_object_changes_from_index_v1': ids,
          'quality_context_reverification_required': rerun,
          'held_record': {'id': 'REQ-BDC-1111', 'decision_bead': 'bdc-49h.16', 'status': 'held; unchanged; no acceptance'},
          'phase_accepted': False}
write(W / 'boundary-freeze.json', freeze)
write(P / 'review/final-freeze.json', freeze)
write(W / 'selected-boundary-rewrites.json', selected)
print('Boundary freeze ready. Reverify actual changed definition contexts:', rerun)
