`openapi.v0.yaml` is vendored unmodified from the `v1.4.2` tag of
[beads](https://github.com/steveyegge/beads), commit
`ce62805ad0bad50d7dd811df43b2e604117c28d7`, path
`internal/httpapi/spec/openapi.v0.yaml`. Its license is in `LICENSE`.

`just v0-regen` checks the generated Rust against this input. The generator
preserves omission, null and empty arrays for all optional nullable and array
properties reachable from request bodies, using `v0::Patch<T>`. A conformance test
checks that policy against the spec. Date-time values remain strings; the
prototype does not validate their RFC 3339 syntax. The schema and generated
code need broader bd wire interoperability review before production use.
