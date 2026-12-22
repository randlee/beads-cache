"""Package final full-corpus reviews, retaining frozen quality for unchanged records."""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
P = ROOT / '.sc/judge-jev'
W = P / 'review/d4-d6'


def read(path):
    return json.loads(Path(path).read_text())


def write(path, obj):
    Path(path).write_text(json.dumps(obj, indent=2) + '\n')


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


freeze = read(P / 'review/final-freeze.json')
assert sha(ROOT / freeze['index']) == freeze['index_sha256']
assert sha(ROOT / freeze['definitions']) == freeze['definitions_sha256']
prior_path = W / 'previous-quality-summary.json'
if not prior_path.exists():
    prior_path.write_bytes((P / 'review/final-quality-summary.json').read_bytes())
prior = read(prior_path)
rewrites = {r['record_id']: r for r in read(W / 'selected-rewrites.json')}
rewrites.update({r['record_id']: r for r in read(W / 'selected-boundary-rewrites.json')})
if (W / 'selected-runtime-rewrites.json').exists():
    rewrites.update({r['record_id']: r for r in read(W / 'selected-runtime-rewrites.json')})
if (W / 'selected-project-mismatch-rewrites.json').exists():
    rewrites.update({r['record_id']: r for r in read(W / 'selected-project-mismatch-rewrites.json')})
if (W / 'selected-project-enforce-rewrites.json').exists():
    rewrites.update({r['record_id']: r for r in read(W / 'selected-project-enforce-rewrites.json')})
context_gate = {r['id']: r for r in read(W / 'boundary-context-gate.json')['data']['records']}
prior_rows = {r['record_id']: r for r in prior['records']}
rows, acceptances = [], []
final_import = read(ROOT / freeze['index'])
final_records = {r['id']: r for r in final_import['requirements'] + final_import['decisions']}
for rid in sorted(set(prior_rows) | set(rewrites)):
    if rid in rewrites:
        prior_row = prior_rows.get(rid, {})
        row = {k: prior_row[k] for k in ('record_id', 'batch') if k in prior_row}
        row.update(rewrites[rid])
        author_dir = Path(row['gate']).parent
        row['input'] = str(author_dir / 'input.json')
        row['result'] = str(author_dir / 'quality-ready.json')
    else:
        row = dict(prior_rows[rid])
    if rid in context_gate:
        gate = context_gate[rid]
        assert gate['pass'] and gate['verdicts'] == ['yes'] * 3 and not gate['borderline'], rid
        row.update({'gate': '.sc/judge-jev/review/d4-d6/boundary-context-gate.json',
                    'raw_results': [f'.sc/judge-jev/review/d4-d6/boundary-context-r{i}.json' for i in range(1, 4)],
                    'verdicts': gate['verdicts'], 'lowest_gating_median': gate['lowest']['median'],
                    'borderline': gate['borderline']})
        row['author_index'] = row.get('index')
        row['private_definitions'] = row.get('definitions')
        row['index'] = freeze['index']
        row['definitions'] = '.sc/judge-jev/review/final-definitions-33-v2.ttl'
        row['final_definitions'] = freeze['definitions']
        row['metadata_only_definition_source_rebinding'] = True
    row.pop('private_context', None)
    actual = []
    for path in row['raw_results']:
        raw = read(ROOT / path)
        assert raw['success'] and raw['data']['dry_run'] is False, (rid, path)
        actual.append(next(r for r in raw['data']['results'] if r['record']['id'] == rid))
    signature = lambda r: (r['tree']['sha256'], r['definitions'], r['record'])
    assert all(signature(r) == signature(actual[0]) for r in actual), rid
    actual_index = actual[0]['record']['source']['raptor_index']
    imported = read(ROOT / actual_index)
    assert next(r for r in imported['requirements'] + imported['decisions'] if r['id'] == rid) == final_records[rid], rid
    row['selected_quality_index'] = actual_index
    row['final_index'] = freeze['index']
    row['selected_request_definition_references'] = actual[0]['definitions']
    row['selected_input_identity_verified_across_three_actual_runs'] = True
    review_path = P / 'review/owner-design-final' / rid / 'cross-record-review.json'
    review = read(review_path)
    assert review['index_sha256'] == freeze['index_sha256'], rid
    assert review['definitions_sha256'] == freeze['definitions_sha256'], rid
    assert len(review['compared_records']) == 32 and rid not in review['compared_records'], rid
    held = rid == 'REQ-BDC-1111'
    assert review['complete'] == (not held), rid
    if not held:
        assert all(f.get('status') == 'resolved' for f in review.get('findings', [])), rid
    assert sha(ROOT / row['file']) == row['sha256'], rid
    assert row['verdicts'] == ['yes'] * 3 and not row['borderline'], rid
    row.update({'cross_record_review': str(review_path.relative_to(ROOT)),
                'review_complete': review['complete'], 'compared_peer_count': 32,
                'acceptance': 'held D7' if held else 'accepted candidate',
                'final_context_basis': ('Three actual final global definition-context runs' if rid in context_gate else
                                       'Fresh private runs; final supplied term/text identical' if rid in rewrites
                                        else 'Frozen final-context gate; object and term/text unchanged')})
    rows.append(row)
    if not held:
        acceptances.append({'id': rid, 'sha256': row['sha256'], 'runs': row['raw_results'],
                            'lowest': row['lowest_gating_median'], 'gate': row['gate'],
                            'cross_record_review': row['cross_record_review'],
                            'index_sha256': freeze['index_sha256'],
                            'definitions_sha256': freeze['definitions_sha256'], 'phase_accepted': False})
assert len(rows) == 33 and len(acceptances) == 32
(P / 'accepted.jsonl').write_text(''.join(json.dumps(r) + '\n' for r in acceptances))
summary = {'freeze': '.sc/judge-jev/review/final-freeze.json', 'record_count': 33,
           'quality_passed': 33, 'accepted_candidates': 32, 'held': ['REQ-BDC-1111'],
           'phase_accepted': False, 'decision_bead': 'bdc-49h.16', 'records': rows,
           'selection_rule': 'Source-authorized fresh candidates including the v0.7.1 baseline; eight actual changed-definition-context gates overlay private scores. Unchanged contexts retain frozen gates. Never select an earlier higher score.',
           'review_coverage': {'new_candidates': list(rewrites), 'final_full_corpus': True,
                               'reviewed_nonheld_candidates': 32, 'peers_each': 32,
                               'boundary_object_changes': ['REQ-BDC-1112', 'REQ-BDC-1123'],
                               'definition_context_reverification': list(context_gate),
                               'held_1111': 'unchanged; no held-A calls or acceptance'}}
write(P / 'review/final-quality-summary.json', summary)
write(W / 'final-quality-summary.json', summary)
table = ['| Record | Three verdicts | Lowest gating median | Review |', '| --- | --- | ---: | --- |']
for r in rows:
    table.append(f"| {r['record_id']} | yes / yes / yes | {r['lowest_gating_median']:.2f} | {'held D7' if r['record_id'] == 'REQ-BDC-1111' else '32 peers; complete'} |")
(P / 'review/final-quality-table.md').write_text('\n'.join(table) + '\n')
print('Packaged 33 quality passes / 32 completed acceptances / held 1111.')
