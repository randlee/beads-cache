# sc-bd-http prototype

Implements the asynchronous sc-beads backend using bd 1.4.2's `/v0` wire types.
The base URL is a mount root. The optional project ID is pinned by the caller's
database configuration, independently of the legacy `ProjectRef` argument.

There are no retries, process launches or environment reads. Tests inject replies
at the HTTP execution boundary and inspect complete requests without sockets,
sleeps or wall-clock assertions. This prototype uses the older `ListQuery`
compatibility alias; parent/status fields and the future full async shared
contract harness remain earlier-wave dependencies.
