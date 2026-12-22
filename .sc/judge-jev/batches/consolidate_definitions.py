# /// script
# requires-python = ">=3.11"
# dependencies = ["rdflib>=7,<8"]
# ///
"""Consolidate existing term bodies; report every changed request definition state."""
import json, hashlib
from collections import defaultdict
from pathlib import Path
from rdflib import Graph, Namespace, RDF, URIRef

B = Path('.sc/judge-jev/batches')
JJ = Namespace('urn:judge-jev:ontology#')
manifest = json.loads((B / 'latest-quality-manifest.json').read_text())
records = manifest['records']
assert len(records) == manifest['record_count']
paths = {Path('.sc/judge-jev/batches/shared.definitions.ttl')}
paths.update(Path(r['definitions']) for r in records)
g = Graph()
source_files = defaultdict(set)
for p in sorted(paths):
    part = Graph().parse(p, format='turtle')
    for s in part.subjects(RDF.type, JJ['Definition']):
        source_files[s].add(str(p))
    for triple in part:
        g.add(triple)

def states(graph):
    out = {}
    for record in records:
        rid = record['record_id']
        uri = URIRef('urn:raptor:repo:beads-cache#' + rid)
        values = set()
        for attachment in graph.subjects(JJ['record'], uri):
            assert graph.value(attachment, JJ['location']) is None, 'location attachment needs explicit handling'
            definitions = set(graph.subjects(JJ['attachedTo'], attachment))
            definitions.update(graph.objects(attachment, JJ['definition']))
            for definition in definitions:
                term = graph.value(definition, JJ['term'])
                text = graph.value(definition, JJ['text'])
                assert term is not None and text is not None, str(definition)
                values.add((str(term), str(text)))
        out[rid] = [{'term': term, 'text': text} for term, text in sorted(values)]
    return out

# Recover actual private request states from recorded definition digests.
# Provider files can be superseded by later source revisions; never guess the old text.
catalog = {}
catalog_properties = {}
historical_definitions = {}
private_metadata = {}
for path in sorted(Path('.sc/judge-jev').rglob('*.ttl')):
    try:
        part = Graph().parse(path, format='turtle')
    except Exception:
        continue
    for subject in part.subjects(RDF.type, JJ['Definition']):
        term = part.value(subject, JJ['term'])
        text = part.value(subject, JJ['text'])
        if term is None or text is None:
            continue
        source = part.value(subject, JJ['source'])
        values = {'term': str(term), 'text': str(text), 'source': str(source) if source is not None else ''}
        canonical = json.dumps(values, sort_keys=True, separators=(',', ':'), ensure_ascii=False)
        digest = hashlib.sha256(canonical.encode('utf-8')).hexdigest()
        catalog[(str(subject), digest)] = (values['term'], values['text'])
        catalog_properties[(str(subject), digest)] = {'values': values, 'file': str(path)}
        historical_definitions[subject] = values['term']
before = {}
for record in records:
    metadata = []
    for raw in record['raw_results']:
        result = next(r for r in json.loads(Path(raw).read_text())['data']['results']
                      if r['record']['id'] == record['record_id'])
        metadata.append(sorted(result.get('definitions', []), key=lambda d: d['iri']))
    assert metadata[0] == metadata[1] == metadata[2], 'Private run contexts changed: ' + record['record_id']
    private_metadata[record['record_id']] = metadata[0]
    values = set()
    for definition in metadata[0]:
        key = (definition['iri'], definition['digest'])
        assert key in catalog, 'Missing historical definition body: ' + repr(key)
        values.add(catalog[key])
    before[record['record_id']] = [{'term': term, 'text': text} for term, text in sorted(values)]
# A source rewrite can replace a provider IRI used by a previously judged consumer.
# Rebind only by the identical term, using its current selected provider.
missing_provider_rebindings = []
promoted_historical_providers = []
for attachment, predicate, provider in list(g.triples((None, JJ['definition'], None))):
    if (provider, RDF.type, JJ['Definition']) in g:
        continue
    term = historical_definitions.get(provider)
    assert term is not None, 'Unknown historical provider: ' + str(provider)
    from rdflib import Literal
    choices = list(g.subjects(JJ['term'], Literal(term)))
    if not choices:
        rid = str(g.value(attachment, JJ['record'])).rsplit('#', 1)[-1]
        refs = [d for d in private_metadata[rid] if d['iri'] == str(provider)]
        assert len(refs) == 1, (rid, provider)
        historic = catalog_properties[(str(provider), refs[0]['digest'])]
        values = historic['values']
        g.add((provider, RDF.type, JJ['Definition']))
        g.add((provider, JJ['term'], Literal(values['term'])))
        g.add((provider, JJ['text'], Literal(values['text'])))
        g.add((provider, JJ['source'], Literal(historic['file'])))
        source_files[provider].add(historic['file'])
        promoted_historical_providers.append({'iri': str(provider), 'term': term,
            'text': values['text'], 'source_snapshot': historic['file'], 'consumer': rid})
        choices = [provider]
    assert len(choices) == 1, (term, choices)
    g.remove((attachment, predicate, provider))
    g.add((attachment, predicate, choices[0]))
    missing_provider_rebindings.append({'attachment': str(attachment), 'old': str(provider),
                                       'current': str(choices[0]), 'term': term})
by_term = defaultdict(list)
for subject in g.subjects(RDF.type, JJ['Definition']):
    assert len(list(g.objects(subject, JJ['term']))) == 1
    assert len(list(g.objects(subject, JJ['text']))) == 1
    by_term[str(g.value(subject, JJ['term']))].append(subject)
preferred_record = {'sc-runtime v0.7.0 template': 'REQ-BDC-1101',
                    'Dolt database': 'REQ-BDC-1105', 'mount root': 'REQ-BDC-1105',
                    'Dolt': 'ADR-BDC-1104', 'conflict hook': 'REQ-BDC-1113', '--json': 'REQ-BDC-1102', '/v0 write': 'REQ-BDC-1108'}
overrides = {'outbox entry': 'A stored record of one local write and its current delivery or resolution state.', 'durable outbox': 'The database records of locally committed writes and their delivery or resolution states, persisted in the write transaction.', '--json': 'The bd CLI flag that requests JSON output.', '/v0 write': "A request to one of the supported write operations issues.create, issues.update, issues.close, issues.reopen, issues.addComment, dependencies.add, issues.claim, issues.release or issues.heartbeat that the daemon accepts after its project check and local validation. A request answered with 400, 404 or 409 is not a write: it commits nothing and enqueues nothing."}
rewrite = {}
proposals = []
for term, candidates in sorted(by_term.items()):
    if len(candidates) < 2 and term not in overrides:
        continue
    texts = {str(g.value(s, JJ['text'])) for s in candidates}
    if len(texts) == 1:
        chosen = sorted(candidates, key=str)[0]
    else:
        assert term in preferred_record, 'Unreviewed duplicate term: ' + term
        matches = [s for s in candidates if any(preferred_record[term] in p for p in source_files[s])]
        assert len(matches) == 1, (term, matches)
        chosen = matches[0]
    if term in overrides:
        from rdflib import Literal
        g.set((chosen, JJ['text'], Literal(overrides[term])))
        g.set((chosen, JJ['source'], Literal('.sc/judge-jev/batches/definition-rulings.json')))
    proposals.append({'owner_authorized_text': term in overrides, 'term': term, 'retained_existing_definition': str(chosen),
                      'retained_existing_text': str(g.value(chosen, JJ['text'])),
                      'retained_source': str(g.value(chosen, JJ['source'])),
                      'variants': [{'iri': str(s), 'text': str(g.value(s, JJ['text'])),
                                    'files': sorted(source_files[s])} for s in sorted(candidates, key=str)]})
    for candidate in candidates:
        rewrite[candidate] = chosen

merged = Graph()
for s, p, o in g:
    replacement = rewrite.get(s, s)
    if replacement != s and p in {JJ['term'], JJ['text'], JJ['source']}:
        continue
    merged.add((replacement, p, rewrite.get(o, o)))
# Owner requires the supported-write definition on the new after-edge record too.
from rdflib import Literal
v0_provider = next(merged.subjects(JJ['term'], Literal('/v0 write')))
for rid in ['REQ-BDC-1121']:
    attachment = URIRef('urn:judge-jev:attachment:phase-e/integrated/v0-write/' + rid)
    merged.add((attachment, RDF.type, JJ['Attachment']))
    merged.add((attachment, JJ['definition'], v0_provider))
    merged.add((attachment, JJ['record'], URIRef('urn:raptor:repo:beads-cache#' + rid)))
# Remove only provider definitions that reach no request. Attached bodies remain intact.
for s in list(merged.subjects(RDF.type, JJ['Definition'])):
    if not list(merged.objects(s, JJ['attachedTo'])) and not list(merged.subjects(JJ['definition'], s)):
        merged.remove((s, None, None))
after = states(merged)
changed = [rid for rid in before if before[rid] != after[rid]]
output = Path('.sc/judge-jev/definitions.ttl')
merged.bind('jj', JJ)
merged.bind('repo', Namespace('urn:raptor:repo:beads-cache#'))
namespaces = set()
for triple in merged:
    for value in triple:
        if not isinstance(value, URIRef):
            continue
        text = str(value)
        position = max(text.rfind('/'), text.rfind('#'))
        if position >= 0:
            namespaces.add(text[:position + 1])
for i, namespace in enumerate(sorted(namespaces)):
    merged.bind('e' + str(i), Namespace(namespace))
serialized = merged.serialize(format='turtle')
assert len(serialized.encode('utf-8')) <= 128 * 1024, 'Definition file exceeds schema size limit'
temporary = output.with_suffix('.ttl.tmp')
temporary.write_text(serialized)
temporary.replace(output)
report = {'source_files': sorted(str(p) for p in paths), 'record_count': len(records),
          'output': str(output), 'proposals': proposals, 'missing_provider_rebindings': missing_provider_rebindings, 'promoted_historical_providers': promoted_historical_providers,
          'changed_request_definition_states': changed,
          'unchanged_request_definition_states': sorted(set(before) - set(changed)),
          'before': before, 'after': after,
          'baseline': 'Exact term/text contexts recovered by matching raw quality definition digests to preserved RDF bodies.',
          'record_text_changed': False,
          'rule': 'Reuse an existing sourced body; never invent a definition or alter a record.'}
(B / 'definition-consolidation.json').write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps({'definitions': len(list(merged.subjects(RDF.type, JJ['Definition']))),
                  'changed_request_states': changed, 'record_text_changed': False}))
