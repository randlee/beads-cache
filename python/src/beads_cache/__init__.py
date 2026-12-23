"""Thin HTTP client; cache, persistence and delivery belong to the daemon."""

import json
from urllib.error import HTTPError
from urllib.parse import quote, urlencode, urlsplit
from urllib.request import Request, urlopen

__all__ = ["Client", "ProblemError"]


class ProblemError(Exception):
    """A daemon refusal, preserving the HTTP status and decoded problem."""

    def __init__(self, status, body):
        self.status = status
        self.code = body.get("code") if isinstance(body, dict) else None
        self.body = body
        super().__init__(f"HTTP {status}: {self.code or 'request failed'}")


def _urllib_transport(method, url, headers, body):
    request = Request(url, data=body, headers=headers, method=method)
    try:
        with urlopen(request) as response:
            return response.status, dict(response.headers), response.read()
    except HTTPError as response:
        with response:
            return response.code, dict(response.headers), response.read()


class Client:
    """Call a database mount on a daemon origin, with an injectable transport."""

    def __init__(self, base_url, db, project_id=None, transport=None):
        parts = urlsplit(base_url)
        if parts.scheme not in ("http", "https") or not parts.netloc:
            raise ValueError("base_url must be an HTTP(S) origin")
        if parts.query or parts.fragment or parts.path.rstrip("/"):
            raise ValueError("base_url must be an origin without path, query or fragment")
        self._mount = base_url.rstrip("/") + "/db/" + quote(db, safe="")
        self._project_id = project_id
        self._transport = transport or _urllib_transport

    def _request(self, method, path, body=None, filters=None, *, health=False):
        url = self._mount + ("/healthz" if health else "/v0/beads/" + path)
        if filters:
            url += "?" + urlencode(filters, doseq=True)
        headers = {"Accept": "application/json"}
        if self._project_id is not None:
            headers["Bd-Project-Id"] = self._project_id
        encoded = None
        if body is not None:
            headers["Content-Type"] = "application/json"
            encoded = json.dumps(body).encode("utf-8")
        status, _, raw = self._transport(method, url, headers, encoded)
        try:
            decoded = json.loads(raw) if raw else None
        except (ValueError, UnicodeDecodeError):
            if 200 <= status < 300:
                raise
            decoded = {"detail": raw.decode("utf-8", errors="replace")}
        if not 200 <= status < 300:
            raise ProblemError(status, decoded)
        return decoded

    def context(self):
        return self._request("GET", "context")

    def healthz(self):
        return self._request("GET", "", health=True)

    def ready(self, **filters):
        return self._request("GET", "ready", filters=filters)

    def blocked(self, **filters):
        return self._request("GET", "blocked", filters=filters)

    def list_issues(self, **filters):
        return self._request("GET", "issues", filters=filters)

    def query_issues(self, query, **filters):
        return self._request("GET", "issues:query", filters={"q": query, **filters})

    def get_issue(self, issue_id):
        return self._request("GET", "issues/" + quote(issue_id, safe=""))

    def create_issue(self, body):
        return self._request("POST", "issues", body)

    def update_issue(self, issue_id, body):
        return self._request("PATCH", "issues/" + quote(issue_id, safe=""), body)

    def close_issue(self, issue_id, body):
        return self._verb(issue_id, "close", body)

    def reopen_issue(self, issue_id, body):
        return self._verb(issue_id, "reopen", body)

    def add_comment(self, issue_id, body):
        return self._request("POST", "issues/" + quote(issue_id, safe="") + "/comments", body)

    def list_dependencies(self, issue_ids):
        return self._request("GET", "dependencies", filters={"issue_id": issue_ids})

    def add_dependencies(self, body):
        return self._request("POST", "dependencies:add", body)

    def claim(self, issue_id, actor):
        return self._verb(issue_id, "claim", {"actor": actor})

    def release(self, issue_id, body):
        return self._verb(issue_id, "release", body)

    def heartbeat(self, issue_id, actor):
        return self._verb(issue_id, "heartbeat", {"actor": actor})

    def _verb(self, issue_id, verb, body):
        return self._request("POST", "issues/" + quote(issue_id, safe="") + ":" + verb, body)
