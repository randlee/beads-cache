# /// script
# dependencies = ["rdflib"]
# ///
"""Verify the owner-selected branch/scope corpus and preserve frozen peers."""
import hashlib
import json
from pathlib import Path
from rdflib import Graph, Literal, Namespace, RDF, URIRef

ROOT = Path(__file__).resolve().parents[4]
P = ROOT / '.sc/judge-jev'
W = P / 'review/branch-scopes'
IDS = sorted(['ADR-BDC-1103', 'ADR-BDC-1105', 'NFR-BDC-1101', 'NFR-BDC-1102',
              'REQ-BDC-1105', 'REQ-BDC-1106', 'REQ-BDC-1107', 'REQ-BDC-1108',
              'REQ-BDC-1111', 'REQ-BDC-1120', 'REQ-BDC-1123', 'REQ-BDC-1124', 'REQ-BDC-1125', 'REQ-BDC-1126', 'REQ-BDC-1127'])
JJ = Namespace('urn:judge-jev:ontology#')
REPO = Namespace('urn:raptor:repo:beads-cache#')
CONTEXT_IDS = ['REQ-BDC-1121']
V0_WRITE = URIRef('urn:judge-jev:definition:phase-e/shared/v0-write')
V0_TEXT = ('An admitted request to a cached write operation in REQ-BDC-1106, after the '
           'project check and local validation. Requests answered with 400, 404 or 409 '
           'are not writes: they commit nothing and enqueue nothing. Forwarded writes are excluded.')

def read(p):
    return json.loads(Path(p).read_text())

def write(p, x):
    Path(p).write_text(json.dumps(x, indent=2) + '\n')

def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()

def objects(index):
    return {r['id']: r for r in index['requirements'] + index['decisions']}

def contexts(g, ids):
    output = {}
    for rid in ids:
        nodes = set()
        for a in g.subjects(JJ.record, REPO[rid]):
            nodes.update(g.objects(a, JJ.definition))
            nodes.update(g.subjects(JJ.attachedTo, a))
        output[rid] = sorted({(str(g.value(n, JJ['term'])), str(g.value(n, JJ.text))) for n in nodes})
    return output

previous = read(P / 'review/final-freeze.json')
write(W / 'previous-freeze.json', previous)
write(W / 'previous-quality-summary.json', read(P / 'review/final-quality-summary.json'))
old = objects(read(ROOT / previous['index']))
index_path = W / 'index-v3.json'
imported = read(index_path)
assert not imported['diagnostics']['issues']
new = objects(imported)
assert len(old) == 33 and len(new) == 37
assert set(new) - set(old) == {'REQ-BDC-1124', 'REQ-BDC-1125', 'REQ-BDC-1126', 'REQ-BDC-1127'}
assert sorted(r for r in old if old[r] != new[r]) == sorted(set(IDS) & set(old))

g = Graph().parse(ROOT / previous['definitions'])
before_contexts = contexts(g, old)
for rid in IDS:
    for a in list(g.subjects(JJ.record, REPO[rid])):
        g.remove((a, None, None))
        g.remove((None, JJ.attachedTo, a))

selected = []
for rid in IDS:
    sub = {'REQ-BDC-1107': 'rewrite-branch-scopes-v2', 'REQ-BDC-1126': 'rewrite-branch-scopes-v4', 'REQ-BDC-1106': 'rewrite-branch-scopes-v3', 'REQ-BDC-1125': 'rewrite-branch-scopes-v2'}.get(rid, 'rewrite-branch-scopes')
    folder = P / 'author' / rid / sub
    ready = read(folder / 'quality-ready.json')
    ready['sha256'] = ready.get('sha256', ready.get('file_sha256'))
    ready['lowest_gating_median'] = ready.get('lowest_gating_median', ready.get('lowest_median'))
    ready.setdefault('source', read(folder / 'input.json')['source'])
    if isinstance(ready['definitions'], str):
        ready['definitions'] = [ready['definitions']] + ([ready['providers']] if ready.get('providers') else [])
    ready['raw_author_manifest'] = str((folder / 'quality-ready.json').relative_to(ROOT))
    assert ready['record_id'] == rid
    assert ready['sha256'] == sha(ROOT / ready['file'])
    assert objects(read(ROOT / ready['index']))[rid] == new[rid]
    gate = next(r for r in read(ROOT / ready['gate'])['data']['records'] if r['id'] == rid)
    assert gate['pass'] and gate['comparable'] and gate['verdicts'].count('yes') >= 2
    assert len(ready['raw_results']) == 3
    results = []
    for path in ready['raw_results']:
        raw = read(ROOT / path)
        assert raw['success'] and raw['data']['dry_run'] is False
        results.append(next(r for r in raw['data']['results'] if r['record']['id'] == rid))
    signature = lambda r: (r['record'], r['tree']['sha256'], r['definitions'])
    assert all(signature(r) == signature(results[0]) for r in results)
    private = Graph()
    paths = ready['definitions']
    if isinstance(paths, str): paths = [paths]
    for path in paths: private.parse(ROOT / path)
    for triple in Graph().parse(folder / 'definitions.ttl'): g.add(triple)
    for d in private.subjects(RDF.type, JJ.Definition):
        for triple in private.triples((d, None, None)):
            if triple[1] != JJ.attachedTo: g.add(triple)
    selected.append({**ready, 'private_context': contexts(private, [rid])[rid],
                     'selected_quality_index': ready['index'],
                     'selected_input_identity_verified_across_three_actual_runs': True})

# Owner authorization01MAGQN0D2ZTVGCXPR3RVXS3JT: canonical existing shared bodies.
for term,canonical in [('Dolt branch','urn:judge-jev:definition:beads-cache/branch-scopes/dolt-branch'),
                       ('registered scope','urn:judge-jev:definition:beads-cache/branch-scopes/registered-scope')]:
    target=URIRef(canonical)
    assert g.value(target,JJ['term'])==Literal(term)
    for d in list(g.subjects(JJ['term'],Literal(term))):
        if d==target:continue
        for a in list(g.objects(d,JJ.attachedTo)):
            g.remove((d,JJ.attachedTo,a));g.add((a,JJ.definition,target))
        for a in list(g.subjects(JJ.definition,d)):
            g.remove((a,JJ.definition,d));g.add((a,JJ.definition,target))
        g.remove((d,None,None))

g.set((V0_WRITE, JJ.text, Literal(V0_TEXT)))
g.set((V0_WRITE, JJ.source, Literal('docs/plans/phase-e/record-briefs.json')))
for d in list(g.subjects(RDF.type, JJ.Definition)):
    if not list(g.objects(d, JJ.attachedTo)) and not list(g.subjects(JJ.definition, d)):
        g.remove((d, None, None))
after_contexts = contexts(g, new)
changed_unchanged = sorted(r for r in old if r not in IDS and before_contexts[r] != after_contexts[r])
assert changed_unchanged == CONTEXT_IDS, changed_unchanged
assert all(term != 'None' and text != 'None' for pairs in after_contexts.values() for term, text in pairs)
refresh = list(CONTEXT_IDS)
for r in selected:
    if r['private_context'] != after_contexts[r['record_id']]: refresh.append(r['record_id'])

assert sorted(refresh) == ['REQ-BDC-1105', 'REQ-BDC-1111', 'REQ-BDC-1121'], sorted(refresh)
graph_path = W / 'definitions-v3.ttl'
g.serialize(graph_path, format='turtle')
(P / 'definitions.ttl').write_bytes(graph_path.read_bytes())
export_path = W / 'definitions-by-record-v3.json'
write(export_path, {'by_record': after_contexts,
                    'changed_consumers': sorted(set(IDS) | set(CONTEXT_IDS)),
                    'unchanged_objects_and_contexts': 21})
freeze = {'index': str(index_path.relative_to(ROOT)), 'index_sha256': sha(index_path),
          'definitions': str(graph_path.relative_to(ROOT)), 'definitions_sha256': sha(graph_path),
          'definition_export': str(export_path.relative_to(ROOT)), 'record_count': 37,
          'normative_object_changes_from_previous_index': IDS,
          'unchanged_objects': 22, 'unchanged_objects_and_contexts': 21,
          'context_refresh': sorted(refresh), 'held_record': None, 'phase_accepted': False,
          'source_commit': '3ee2a69',
          'definition_ruling': '01MAGP6EZSRSP62JC6EG05627C / 3e49dbc',
          'canonical_branch_definition_ruling': '01MAGQN0D2ZTVGCXPR3RVXS3JT',
          'capability_source': '3ee2a69', 'client_preflight_source': '454b920'}
write(W / 'freeze.json', freeze)
write(W / 'selected-rewrites.json', selected)
print('Frozen37 objects; selected15 candidates; definition-context refresh:', sorted(refresh))
