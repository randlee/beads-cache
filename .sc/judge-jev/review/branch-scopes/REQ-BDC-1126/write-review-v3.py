# /// script
# dependencies = ["rdflib"]
# ///
import json,hashlib
from pathlib import Path
from rdflib import Graph,Namespace,RDF
B=Path('.sc/judge-jev/review/branch-scopes');W=B/'REQ-BDC-1126';sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest();A='REQ-BDC-1126';JJ=Namespace('urn:judge-jev:ontology#')
q=json.loads((W/'cross-record-review-v2.json').read_text());oldidx=json.loads((B/'index-v2.json').read_text());idx=json.loads((B/'index-v3.json').read_text());oldby={r['id']:r for r in oldidx['requirements']+oldidx['decisions']};by={r['id']:r for r in idx['requirements']+idx['decisions']}
assert sha(B/'index-v3.json')=='d4d303699cb076dbd400e9d376e963f55cfbc70bbae01e22c41726b9da32d8a8';assert sha(B/'definitions-v3.ttl')=='88f87ffb08ca86f9f8f2523010059e5ddf706add7d80cc30a1696d1234ed4659'
def contexts(p):
 g=Graph().parse(p);out={}
 for a in g.subjects(RDF.type,JJ.Attachment):
  r=g.value(a,JJ.record)
  if r is None:continue
  for d in set(g.objects(a,JJ.definition))|set(g.subjects(JJ.attachedTo,a)):
   body=(str(d),str(g.value(d,JJ['term'])),str(g.value(d,JJ.text)),str(g.value(d,JJ.source)))
   out.setdefault(str(r).split('#')[-1],set()).add(body)
 return out
c2=contexts(B/'definitions-v2.ttl');c3=contexts(B/'definitions-v3.ttl');unchanged=[r for r in by if oldby[r]==by[r] and c2[r]==c3[r]];changed=sorted(set(by)-set(unchanged));assert changed==['REQ-BDC-1106','REQ-BDC-1125'];assert A in unchanged and len(unchanged)==35
proof={'index_v2_sha256':sha(B/'index-v2.json'),'index_v3_sha256':sha(B/'index-v3.json'),'definitions_v2_sha256':sha(B/'definitions-v2.ttl'),'definitions_v3_sha256':sha(B/'definitions-v3.ttl'),'method':'Parsed JSON equality of complete Raptor objects; per-record RDF attachment resolution equality of definition IRI, exact term, exact text and exact source. Attachment identifiers do not change term meaning.','unchanged_objects_and_attached_contexts':sorted(unchanged),'changed_objects_or_contexts':changed,'candidate_object_and_context_unchanged':True,'retained_peer_review_count':34}
(W/'v2-v3-equality-proof.json').write_text(json.dumps(proof,indent=2)+'\n')
live=json.loads((W/'crosscheck-delta-v3-live.json').read_text());dry=json.loads((W/'crosscheck-delta-v3-dry.json').read_text());assert live['success'] and dry['success'];d=live['data'];assert d['dry_run'] is False and not d['skipped'];assert {e['partner'] for e in d['entries']}==set(changed)
notes={
'REQ-BDC-1106':"The 28-token cached baseline now includes supported search/update-claim/list-filter behaviours. Additional forwarded capability tokens are advertised only for reachable HTTP upstream, exactly matching 1126.S1. Unsupported behaviours of cached operations are excluded even when bd reports them; cached-operation membership in 1126 is operation-level and does not turn an unsupported cached argument into an uncached forwarded request. Advertisement remains distinct from forwarding response ownership. Offered means spec-defined, independently of the advertised list. No conflict, overlap or source gap.",
'REQ-BDC-1125':"Client preflight now explicitly refuses capability-dependent arguments absent from target context before the operation request while allowing context discovery. A command refused locally creates no operation request subject to 1126. Supported arguments generate the pinned HTTP messages; an offered uncached operation reaching the daemon receives 1126's transport-conditioned response after validation. Both clients can discover context and issue/refuse the same requests, preserving --json equivalence. No forwarding is required for a cached unsupported behaviour and no daemon error response is mandated for a command the client never sends. No conflict, overlap or source gap."
}
exp=json.loads((B/'definitions-by-record-v3.json').read_text())['by_record'];briefs=json.load(open('docs/plans/phase-e/record-briefs.json'));sources={b['record_id']:b['source'] for b in briefs if b.get('record_id') in changed}
for p in q['pair_readings']:
 r=p['pair'][1]
 if r in changed:
  p.update({'finding':'none','status':'no finding','reading':notes[r],'whole_peer_object_read':True,'peer_object_sha256':hashlib.sha256(json.dumps(by[r],sort_keys=True,ensure_ascii=False).encode()).hexdigest(),'attached_definitions_read':True,'attached_term_count':len(exp[r]),'split_comparisons':len([e for e in d['entries'] if e['partner']==r]),'imported_evidence':by[r]['requirement_statement'],'review_snapshot':'V3 delta','source':sources[r]})
 else:p['review_snapshot']='V2 full review carried forward through verified object and attached-context equality'
peers=sorted(set(by)-{A});assert len(peers)==36 and {p['pair'][1] for p in q['pair_readings']}==set(peers)
q.update({'complete':True,'outcome':'pass','compared_records':peers,'compared_record_count':36,'compared_record_ids':peers,'index':str(B/'index-v3.json'),'index_sha256':sha(B/'index-v3.json'),'definitions':str(B/'definitions-v3.ttl'),'definitions_sha256':sha(B/'definitions-v3.ttl'),'definition_export':str(B/'definitions-by-record-v3.json'),'definition_verification':str(W/'definitions-v3-verification.json'),'attached_unique_definitions_read':153,'attached_record_term_entries_read':312,'candidate_snapshot':by[A],'dry_run':str(W/'crosscheck-delta-v3-dry.json'),'live':str(W/'crosscheck-delta-v3-live.json'),'actual_live':True,'split_pairs':87,'delta_split_pairs':d['pairs'],'delta_requests':d['requests'],'requests':12,'requests_note':'11 V2 full-corpus requests plus 1 V3 delta request; final 87-pair coverage retains 80 unchanged-peer V2 comparisons and replaces 5 obsolete changed-peer comparisons with 7 fresh ones.','skipped':d['skipped'],'raw_paths':[str(W/'crosscheck-dry-v2.json'),str(W/'crosscheck-dry-v2.stderr'),str(W/'crosscheck-live-v2.json'),str(W/'crosscheck-live-v2.stderr'),str(W/'crosscheck-delta-v3-dry.json'),str(W/'crosscheck-delta-v3-dry.stderr'),str(W/'crosscheck-delta-v3-live.json'),str(W/'crosscheck-delta-v3-live.stderr')],'previous_review':str(W/'cross-record-review-v2.json'),'lineage':{'previous_review_sha256':sha(W/'cross-record-review-v2.json'),'previous_index_sha256':sha(B/'index-v2.json'),'previous_definitions_sha256':sha(B/'definitions-v2.ttl'),'equality_proof':str(W/'v2-v3-equality-proof.json'),'equality_proof_sha256':sha(W/'v2-v3-equality-proof.json'),'retained_peers':sorted(set(unchanged)-{A}),'newly_reviewed_peers':changed,'source_commits':{'REQ-BDC-1106':'3ee2a69','REQ-BDC-1125':'454b920'}}})
q['source_coverage']['v3_related_source_review']={'source_commits':['3ee2a69','454b920'],'changed_sources':sources,'candidate_source_unchanged':True,'result':'No missing 1126 source duty and no newly conflicting obligation: capability filtering and client refusal are separate from the validated daemon response path.'}
q['definition_review']='The V3 export was verified exactly against RDF attachment resolution. Both changed records and all attached term bodies were read fresh. The remaining 35 objects and their exact definition bodies (including candidate) were verified equal to V2, carrying forward the full manual review of 34 unchanged peers.'
(W/'cross-record-review.json').write_text(json.dumps(q,indent=2)+'\n');print('manifest_sha256',sha(W/'cross-record-review.json'));print('complete',q['complete'],'scope',len(peers),'retained',34,'fresh',2,'unresolved',q['unresolved_findings'])
