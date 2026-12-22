# Generated application

## Operations and API documentation

Register each shared operation in `crates/daemon/src/ops.rs` and declare its
dotted name and request type in `crates/api-types`. The HTTP path, MCP tool and
CLI command derive their names from that constant. Change the operation's
`Surfaces` to omit HTTP or MCP. Add HTTP-only or MCP-only extensions to the
native router for that presentation.

`just setup` generates the OpenAPI and enabled MCP tool snapshots.
After changing a route, tool or schema, run `just api-bless` and commit the
files in `api/`. Run `just api-check` to compare them with the current code.
Set `POSTGRES_DATABASE_URL` or `MYSQL_DATABASE_URL` to run live
response-schema tests for the corresponding layout.

## SQLite schema

SQLite opens the application file using the shared runtime database adapter.
The application schema will be added in a later phase E wave.

## Cargo package names

Cargo package names use `<project-name>-<crate-directory>`. For example,
`cargo test -p beads-cache-api-types` selects the package in
`crates/api-types`. Use `api_types` in Rust imports.
