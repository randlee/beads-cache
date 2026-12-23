"""Controlled transport fixtures: no sockets, processes, time or retries."""

import json
from urllib.parse import parse_qs, urlsplit

import pytest

from beads_cache import Client, ProblemError


class Transport:
    def __init__(self, status=200, response=None):
        self.status = status
        self.response = {"id": "p-a", "title": "unchanged wire row"} if response is None else response
        self.calls = []

    def __call__(self, method, url, headers, body):
        self.calls.append((method, url, headers, body))
        return self.status, {"Content-Type": "application/json"}, json.dumps(self.response).encode()


@pytest.mark.parametrize("name,args,method,suffix,body", [
    ("context", (), "GET", "/v0/beads/context", None),
    ("healthz", (), "GET", "/healthz", None),
    ("ready", (), "GET", "/v0/beads/ready", None),
    ("blocked", (), "GET", "/v0/beads/blocked", None),
    ("list_issues", (), "GET", "/v0/beads/issues", None),
    ("query_issues", ("status=open",), "GET", "/v0/beads/issues:query", None),
    ("get_issue", ("p-a",), "GET", "/v0/beads/issues/p-a", None),
    ("create_issue", ({"title": "new"},), "POST", "/v0/beads/issues", {"title": "new"}),
    ("update_issue", ("p-a", {"expected_version": "3"}), "PATCH", "/v0/beads/issues/p-a", {"expected_version": "3"}),
    ("close_issue", ("p-a", {}), "POST", "/v0/beads/issues/p-a:close", {}),
    ("reopen_issue", ("p-a", {}), "POST", "/v0/beads/issues/p-a:reopen", {}),
    ("add_comment", ("p-a", {"text": "hello"}), "POST", "/v0/beads/issues/p-a/comments", {"text": "hello"}),
    ("list_dependencies", (["p-a", "p-b"],), "GET", "/v0/beads/dependencies", None),
    ("add_dependencies", ({"dependencies": []},), "POST", "/v0/beads/dependencies:add", {"dependencies": []}),
    ("claim", ("p-a", "me"), "POST", "/v0/beads/issues/p-a:claim", {"actor": "me"}),
    ("release", ("p-a", {}), "POST", "/v0/beads/issues/p-a:release", {}),
    ("heartbeat", ("p-a", "me"), "POST", "/v0/beads/issues/p-a:heartbeat", {"actor": "me"}),
])
def test_each_wire_operation(name, args, method, suffix, body):
    wire = Transport()
    client = Client("http://daemon.test", "db name", "project-123", wire)
    assert getattr(client, name)(*args) == wire.response
    assert len(wire.calls) == 1
    got_method, url, headers, raw = wire.calls[0]
    assert (got_method, urlsplit(url).path) == (method, "/db/db%20name" + suffix)
    assert headers["Bd-Project-Id"] == "project-123"
    assert (json.loads(raw) if raw is not None else None) == body
    if name == "query_issues":
        assert parse_qs(urlsplit(url).query) == {"q": ["status=open"]}
    if name == "list_dependencies":
        assert parse_qs(urlsplit(url).query) == {"issue_id": ["p-a", "p-b"]}


def test_repeated_filters_and_escaped_issue_ids():
    wire = Transport()
    client = Client("http://daemon.test", "p", transport=wire)
    client.list_issues(id=["p-a", "p-b"], label=["x", "y"])
    assert parse_qs(urlsplit(wire.calls[0][1]).query) == {"id": ["p-a", "p-b"], "label": ["x", "y"]}
    client.get_issue("p/a:close")
    assert wire.calls[1][1].endswith("issues/p%2Fa%3Aclose")
    assert "Bd-Project-Id" not in wire.calls[0][2]


def test_problem_preserved_without_retry_or_local_mutation():
    problem = {"code": "precondition_failed", "status": 409, "actual": "4", "expected": "3"}
    wire = Transport(409, problem)
    with pytest.raises(ProblemError) as caught:
        Client("http://daemon.test", "p", transport=wire).update_issue("p-a", {"expected_version": "3"})
    assert (caught.value.status, caught.value.code, caught.value.body) == (409, "precondition_failed", problem)
    assert len(wire.calls) == 1


@pytest.mark.parametrize("url", ["file:///tmp/daemon", "http://daemon.test?a=b", "http://daemon.test#frag", "http://daemon.test/mount"])
def test_invalid_origin_rejected_before_transport(url):
    wire = Transport()
    with pytest.raises(ValueError):
        Client(url, "p", transport=wire)
    assert wire.calls == []
