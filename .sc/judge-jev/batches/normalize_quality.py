"""Normalize the five coordinator manifests without changing their evidence."""
import hashlib, json, sys
from pathlib import Path
B=Path('.sc/judge-jev/batches')
full_path=Path(sys.argv[1] if len(sys.argv)>1 else '.sc/judge-jev/review/full-index.json')
full=json.loads(full_path.read_text())
current={r['id']:r for k in ['requirements','decisions'] for r in full[k]}
rows=[]
for n in range(1,6):
    manifest=B/f'batch-{n}/quality-summary.json'
    data=json.loads(manifest.read_text());items=data['records']
    items=list(items.values()) if isinstance(items,dict) else items
    for item in items:
        rid=item.get('record_id',item.get('id'));w=Path('.sc/judge-jev/author')/rid
        gate=Path(item.get('gate',item.get('gate_path',str(w/'gate.json'))))
        index=Path(item.get('index',item.get('index_path',str(w/'index.json'))))
        defs=item.get('definitions')
        files=item.get('definitions_files',item.get('definitions_paths',[]))
        if isinstance(defs,list):files=defs;defs=None
        if not defs:
            own=[p for p in files if '/'+rid+'/' in p and p.endswith('.ttl') and 'shared' not in Path(p).name and 'provider' not in Path(p).name]
            assert len(own)<=1,(rid,own)
            defs=own[0] if own else str(w/'definitions.ttl')
        g=json.loads(gate.read_text())['data']['records'];g=next(x for x in g if x['id']==rid)
        assert g['pass'] and g['comparable'] and len(g['verdicts'])==3, rid
        private=json.loads(index.read_text())
        assert not private['diagnostics']['issues'], rid
        match=[r for key in ['requirements','decisions'] for r in private[key] if r['id']==rid]
        assert len(match)==1 and match[0]==current[rid], 'Full/private imported record mismatch: '+rid
        raw=item.get('raw_results',item.get('raw_run_paths',[]))
        if not raw:
            names={x['run'] for x in item.get('deciding_runs',[])}
            for p in sorted(gate.parent.glob('*.json')):
                value=json.loads(p.read_text())
                if not isinstance(value,dict):continue
                result=value.get('data') or {}
                if not isinstance(result,dict) or result.get('dry_run') or not result.get('results'):continue
                results=result['results']
                if not isinstance(results,list) or not all(r.get('verdict') in {'yes','no'} for r in results) or not any(r.get('record',{}).get('id')==rid for r in results):continue
                if names and result.get('log',{}).get('run') not in names:continue
                raw.append(str(p))
        assert len(raw)==3,(rid,raw)
        runs=[json.loads(Path(p).read_text())['data']['log']['run'] for p in raw]
        target = Path(f'docs/records/{rid}.md')
        target_hash = hashlib.sha256(target.read_bytes()).hexdigest()
        claimed_hash = item.get('record_sha256', item.get('target_sha256', item.get('sha256')))
        if claimed_hash:
            assert claimed_hash == target_hash, 'Selected target hash mismatch: ' + rid
        private_path = item.get('private_record_path', item.get('private_target'))
        if private_path:
            assert Path(private_path).read_bytes() == target.read_bytes(), 'Selected private target mismatch: ' + rid
        row={'record_id':rid,'batch':n,'file':f'docs/records/{rid}.md','gate':str(gate),'index':str(index),
             'definitions':str(defs),'definition_files':files,'raw_results':raw,'run_names':runs,
             'result':item.get('result',item.get('author_result_path',item.get('quality_evidence',str(w/'result.json')))),
             'input':item.get('source_brief',item.get('source_input',item.get('input_brief_path',str(w/'input.json')))),
             'source_manifest':str(manifest),'verdicts':g['verdicts'],'lowest_gating_median':g['lowest']['median'],
             'borderline':g['borderline'],'sha256':hashlib.sha256(Path(f'docs/records/{rid}.md').read_bytes()).hexdigest()}
        assert Path(row['definitions']).is_file(), row
        rows.append(row)
assert len(rows)==len(current) and {r['record_id'] for r in rows}==set(current)
(B/'latest-quality-manifest.json').write_text(json.dumps({'records':sorted(rows,key=lambda x:x['record_id']),
 'full_index':str(full_path),'record_count':len(rows),'private_full_records_identical':True},indent=2)+'\n')
print(str(len(rows))+' passing three-run gates; selected private imports equal full-corpus records')
