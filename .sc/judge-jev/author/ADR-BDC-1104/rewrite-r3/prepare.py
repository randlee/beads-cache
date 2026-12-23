# /// script
# dependencies = ["rdflib"]
# ///
import json
from pathlib import Path
from rdflib import Graph, Namespace, RDF, URIRef
w=Path('.sc/judge-jev/author/ADR-BDC-1104/rewrite-r3'); rid='ADR-BDC-1104'
b=json.loads((w/'input.json').read_text()); f=Path(b['file']);assert not f.exists()
s=(w/'template-draft.md').read_text()
s=s.replace('### Context\n\n', '''### Context

The cache must preserve two-sided changes when a local write conflicts with bd. bd is backed by Dolt; edits on both sides are rare, but losing either version is unacceptable.

''')
s=s.replace('### Decision\n\n', '''### Decision

Store each conflict as base, ours and theirs, as Dolt does, and keep both versions until resolved. A conflicted create has no base: store its base as absent, never as a fabricated row.

''')
s=s.replace('### Rationale\n\n', '''### Rationale

The Dolt conflict model preserves the two versions for resolution instead of discarding data or preventing offline work.

''')
s=s.replace('### Consequences', '''### Consequences

**Positive:**

- Neither version is discarded.
- Matching Dolt's conflict shape makes resolution familiar.
- A hook can notify whoever must resolve a conflict.

**Negative:**

- Unresolved conflicts accumulate until a person or agent resolves them.
- Serving the local version while a conflict is open means the cache and bd disagree for that issue.
- For a conflict with an existing base, storing base, ours and theirs triples the rows; a conflicted create has no base row.

### Alternatives Considered

#### Alternative 1: Last-writer-wins

**Why Rejected:**

It loses data by discarding one version.

#### Alternative 2: Refuse-on-conflict

**Why Rejected:**

It blocks offline work.
''')
f.write_text(s.rstrip()+'\n')
g=Graph().parse('.sc/judge-jev/review/r3/definitions.ttl'); jj=Namespace('urn:judge-jev:ontology#'); repo=Namespace('urn:raptor:repo:beads-cache#')
terms=['cache','bd','Dolt','conflict','base','ours','theirs','both versions','conflicted create']
own=Graph(); prov=Graph()
for i,term in enumerate(terms):
 defs=list(g.subjects(jj['term'], None))
 matches=[d for d in defs if str(g.value(d,jj['term']))==term]
 assert matches,(term,'missing')
 texts={str(g.value(d,jj.text)) for d in matches};assert len(texts)==1,(term,texts)
 d=matches[0];a=URIRef(f'urn:judge-jev:attachment:beads-cache/{rid}/r3/{i}')
 own.add((a,RDF.type,jj.Attachment));own.add((a,jj.record,repo[rid]));own.add((a,jj.definition,d))
 for t in g.triples((d,None,None)):
  if t[1]!=jj.attachedTo:prov.add(t)
 own.bind('jj',jj);prov.bind('jj',jj)
own.serialize(w/'definitions.ttl',format='turtle');prov.serialize(w/'providers.ttl',format='turtle')
(w/'source-check.json').write_text(json.dumps({'concern':b['concern'],'source':b['source'],'source_commit':'3f773b1','ruling':'01MAG42MA06K1A0EGD1PQA394R','structure':'caller-rendered template filled once; no old candidate copied','term_lookup':[{'term':t} for t in terms]},indent=2)+'\n')
