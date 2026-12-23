from pathlib import Path
import json
W=Path('.sc/judge-jev/author/REQ-BDC-1113/rewrite-r3')
b=json.loads((W/'input.json').read_text());f=Path(b['file']); assert not f.exists()
d=(W/'template-draft.md').read_text()
assert '## '+b['record_id']+':' in d and '**Status:** Approved' in d
statements=[
'When a conflict hook job is configured, recording a conflict MUST run that job once with the conflict’s database, issue id, base, ours and theirs, with base = null for a conflicted create.',
'When no conflict hook job is configured, recording a conflict MUST run no conflict hook job.',
'A conflict hook job that fails or times out MUST NOT stop outbox delivery.'
]
d=d.replace('### Requirement Statement','### Requirement Statement\n\n**MUST statements:**\n\n'+ '\n'.join('- '+s for s in statements[:2])+'\n\n**MUST NOT statements:**\n\n- '+statements[2]+'\n')
d=d.replace('### Rationale','### Rationale\n\nThe configured hook receives the versions needed to resolve the recorded conflict. A conflicted create has no prior row, so its base is null. Hook execution is conditional on configuration and its failure does not prevent delivery.\n')
d=d.replace('### Success Criteria','### Success Criteria\n\n**Acceptance Criteria:**\n\n- [ ] With a configured job and a recorded conflict, a controlled invoker observes one call containing the database, issue id, base, ours and theirs.\n- [ ] For a conflicted create, that call carries base = null rather than a fabricated row.\n- [ ] With no configured job, recording a conflict produces no job invocation.\n- [ ] With a controlled invoker returning failure or timeout, outbox delivery continues.\n')
f.write_text(d+'\n')
(W/'concern-check.json').write_text(json.dumps({'concern':b['concern'],'statement_limit':3,'statements':[{'statement':i+1,'text':s,'same_concern':True} for i,s in enumerate(statements)],'source':b['source'],'ruling':'01MAG42MA06K1A0EGD1PQA394R: conflicted create hook base = null, never fabricated'},indent=2)+'\n')
