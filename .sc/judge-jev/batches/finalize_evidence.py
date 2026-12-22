"""Assemble selected quality and review evidence without invoking a judge."""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
P = ROOT / '.sc/judge-jev'


def read(path):
    return json.loads((ROOT / path).read_text())


def write(path, value):
    (ROOT / path).write_text(json.dumps(value, indent=2) + '\n')


def sha(path):
    return hashlib.sha256((ROOT / path).read_bytes()).hexdigest()


freeze = read('.sc/judge-jev/review/final-freeze.json')
assert sha(freeze['index']) == freeze['index_sha256']
assert sha(freeze['definitions']) == freeze['definitions_sha256']
assert sha('.sc/judge-jev/definitions.ttl') == freeze['definitions_sha256']
assert not freeze['phase_accepted']
manifest = read('.sc/judge-jev/batches/latest-quality-manifest.json')
contexts = read('.sc/judge-jev/batches/definition-consolidation.json')
export = read(freeze['definition_export'])
assert contexts['after'] == export['by_record']
assert export['changed_from_reviewed_v2'] == []
changed = set(contexts['changed_request_definition_states'])
records = []
accepted = []
for item in manifest['records']:
    rid = item['record_id']
    assert sha(item['file']) == item['sha256']
    gate_path = item['gate']
    raws = item['raw_results']
    basis = 'private: final term/text context unchanged'
    if rid in changed:
        stem = 'definition-admission' if rid == 'REQ-BDC-1121' else 'definition-context'
        gate_path = f'.sc/judge-jev/review/{stem}-gate.json'
        raws = [f'.sc/judge-jev/review/{stem}-r{i}.json' for i in range(1, 4)]
        basis = 'global: actual final term/text context'
    gate = next(r for r in read(gate_path)['data']['records'] if r['id'] == rid)
    assert gate['pass'] and gate['verdicts'] == ['yes'] * 3 and not gate['borderline'], rid
    assert gate['lowest']['median'] >= .55
    assert len(raws) == 3 and all((ROOT / f).is_file() for f in raws)
    review_path = f'.sc/judge-jev/author/{rid}/cross-record-review.json'
    review = read(review_path)
    index_hash = review.get('index_sha256') or review.get('final_index', {}).get('sha256')
    assert index_hash == freeze['index_sha256'], rid
    assert freeze['definitions_sha256'] in json.dumps(review), rid
    peers = review.get('compared_records', review.get('compared_record_ids', []))
    assert len(peers) == 31 and rid not in peers, rid
    held = rid == 'REQ-BDC-1111'
    assert review['complete'] == (not held), rid
    if not held:
        assert all(f.get('status') == 'resolved' for f in review.get('findings', [])), rid
    record = {
        **item, 'gate': gate_path, 'raw_results': raws,
        'verdicts': gate['verdicts'], 'lowest_gating_median': gate['lowest']['median'],
        'borderline': gate['borderline'], 'final_context_basis': basis,
        'cross_record_review': review_path, 'compared_peer_count': len(peers),
        'review_complete': review['complete'], 'acceptance': 'held D7' if held else 'accepted candidate',
    }
    records.append(record)
    if not held:
        accepted.append({'id': rid, 'sha256': item['sha256'], 'runs': raws,
                         'lowest': gate['lowest']['median'], 'gate': gate_path,
                         'cross_record_review': review_path,
                         'index_sha256': freeze['index_sha256'],
                         'definitions_sha256': freeze['definitions_sha256'],
                         'phase_accepted': False})
assert len(records) == 32 and len(accepted) == 31
write('.sc/judge-jev/review/final-quality-summary.json', {
    'freeze': '.sc/judge-jev/review/final-freeze.json', 'record_count': 32,
    'quality_passed': 32, 'accepted_candidates': 31, 'held': ['REQ-BDC-1111'],
    'phase_accepted': False, 'decision_bead': 'bdc-49h.16', 'records': records,
    'selection_rule': 'Final actual context; never select an earlier higher score. Failed old1108 preserved, not selected.',
})
(P / 'accepted.jsonl').write_text(''.join(json.dumps(x) + '\n' for x in accepted))
table = ['| Record | Three verdicts | Lowest gating median | Review |',
         '| --- | --- | ---: | --- |']
for r in records:
    table.append(f"| {r['record_id']} | yes / yes / yes | {r['lowest_gating_median']:.2f} | {'held D7' if r['acceptance'] == 'held D7' else '31 peers; complete'} |")
(P / 'review/final-quality-table.md').write_text('\n'.join(table) + '\n')
print('Verified 32 quality passes, 31 completed candidate reviews, one owner hold.')
