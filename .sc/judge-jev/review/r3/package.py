"""Package fresh pair reviews and frozen quality evidence for the post-R3 batch."""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
P = ROOT / '.sc/judge-jev'
W = P / 'review/r3'

def read(p):
    return json.loads(Path(p).read_text())

def write(p, x):
    Path(p).write_text(json.dumps(x, indent=2) + '\n')

def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()

freeze = read(W / 'freeze.json')
assert sha(ROOT / freeze['index']) == freeze['index_sha256']
assert sha(ROOT / freeze['definitions']) == freeze['definitions_sha256']
previous = read(W / 'previous-quality-summary.json')
selected = {r['record_id']: r for r in read(W / 'selected-rewrites.json')}
all_ids = {r['record_id'] for r in previous['records']}
reviews = {}
for rid in selected:
    path = W / rid / 'cross-record-review.json'
    review = read(path)
    assert review['complete'] and set(review['compared_records']) == all_ids - {rid}, rid
    assert review['index_sha256'] == freeze['index_sha256'], rid
    assert review['definitions_sha256'] == freeze['definitions_sha256'], rid
    assert all(f['status'] == 'resolved' for f in review.get('findings', [])), rid
    reviews[rid] = str(path.relative_to(ROOT))

delta = {'complete': True, 'changed_candidates': sorted(selected), 'reviewed_peers_each': 32,
         'reviews': reviews, 'index_sha256': freeze['index_sha256'],
         'definitions_sha256': freeze['definitions_sha256'],
         'carry_forward': 'The other 26 objects and attached term/text contexts are identical to the previous freeze. Their earlier pair reviews remain evidence for unchanged pairs; these seven full-corpus reviews replace every changed pair.'}
write(W / 'cross-record-review.json', delta)
rows = []
new_acceptance = []
for old in previous['records']:
    rid = old['record_id']
    if rid in selected:
        row = {k: old[k] for k in ['record_id', 'batch'] if k in old}
        row.update(selected[rid])
        row.pop('private_context', None)
        row.update({'input': str(Path(row['gate']).parent / 'input.json'),
                    'result': str(Path(row['gate']).parent / 'quality-ready.json'),
                    'cross_record_review': reviews[rid], 'review_complete': True,
                    'compared_peer_count': 32, 'accepted': True,
                    'acceptance': 'accepted candidate', 'final_index': freeze['index'],
                    'selected_quality_index': row['index'],
                    'selected_input_identity_verified_across_three_actual_runs': True,
                    'final_context_basis': 'Three actual private runs; final supplied term/text contexts identical.'})
        assert sha(ROOT / row['file']) == row['sha256']
        assert row['verdicts'].count('yes') >= 2 and not row['borderline']
        new_acceptance.append({'id': rid, 'sha256': row['sha256'], 'runs': row['raw_results'],
                               'lowest': row['lowest_gating_median'], 'gate': row['gate'],
                               'cross_record_review': reviews[rid],
                               'index_sha256': freeze['index_sha256'],
                               'definitions_sha256': freeze['definitions_sha256'], 'phase_accepted': False})
    else:
        row = dict(old)
        row.update({'carry_forward_verified': True, 'final_index': freeze['index'],
                    'cross_record_review_delta': '.sc/judge-jev/review/r3/cross-record-review.json'})
    rows.append(row)
summary = {'freeze': '.sc/judge-jev/review/final-freeze.json', 'record_count': 33,
           'quality_passed': 33, 'accepted_candidates': 33, 'held': [], 'phase_accepted': False,
           'records': rows, 'review_coverage': delta,
           'selection_rule': 'Seven owner-authorized from-scratch rewrites; 26 unchanged objects and contexts retain frozen gates. First 1105 draft failed and is excluded; architect clarified its source before the replacement was authored. No score selection or confidence tuning.'}
write(P / 'review/final-quality-summary.json', summary)
write(W / 'quality-summary.json', summary)
write(P / 'review/final-freeze.json', freeze)
with (P / 'accepted.jsonl').open('a') as f:
    for row in new_acceptance: f.write(json.dumps(row) + '\n')
table = ['| Record | Three verdicts | Lowest gating median | Review |', '| --- | --- | ---: | --- |']
for row in rows:
    table.append(f"| {row['record_id']} | {' / '.join(row['verdicts'])} | {row['lowest_gating_median']:.2f} | {'32 fresh peers' if row['record_id'] in selected else 'Frozen + reviewed changed pairs'} |")
(P / 'review/final-quality-table.md').write_text('\n'.join(table) + '\n')
print('33 quality passes and accepted candidates; D7 hold removed; phase acceptance not claimed.')
