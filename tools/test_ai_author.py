"""Tests for tools/ai_author.py. No real network: a tiny in-process HTTP server stands in for LM Studio."""
import json
import os
import sys
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ai_author  # noqa: E402


class FakeServer:
    """Serves a canned chat-completions body and records every request body it receives."""

    def __init__(self, content):
        self.content = content
        self.requests = []

        outer = self

        class Handler(BaseHTTPRequestHandler):
            def do_POST(self):
                length = int(self.headers.get("Content-Length", 0))
                raw = self.rfile.read(length)
                outer.requests.append(json.loads(raw))
                body = json.dumps({"choices": [{"message": {"content": outer.content}}]}).encode("utf-8")
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, *args):  # keep the test output clean
                pass

        self.httpd = HTTPServer(("127.0.0.1", 0), Handler)
        self.port = self.httpd.server_address[1]
        self.url = f"http://127.0.0.1:{self.port}/v1"
        self.thread = threading.Thread(target=self.httpd.serve_forever, daemon=True)

    def __enter__(self):
        self.thread.start()
        return self

    def __exit__(self, *exc):
        self.httpd.shutdown()
        self.httpd.server_close()


def make_pack(entries):
    return {"schema": 1, "app": "test", "generated": "rules", "entries": entries}


def entry(plain, status, title=None, topic=None):
    return {"title": title, "plain": plain, "topic": topic, "steps": [], "status": status}


class AuthorTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.packs = self.tmp.name

    def tearDown(self):
        self.tmp.cleanup()

    def write_pack(self, entries):
        path = os.path.join(self.packs, "test.json")
        with open(path, "w", encoding="utf-8") as f:
            json.dump(make_pack(entries), f)
        return path

    def read_pack(self):
        with open(os.path.join(self.packs, "test.json"), encoding="utf-8") as f:
            return json.load(f)

    def served_json(self):
        # A fenced JSON reply, the way a chatty local model likes to format it.
        items = {
            "items": [
                {"id": "alpha", "title": "Alpha thing", "plain": "Does the alpha thing for you.", "steps": ["Pick a start point"], "topic": "Drawing", "unsure": False},
                {"id": "beta", "title": "Beta", "plain": "", "steps": [], "topic": "Drawing", "unsure": False},  # invalid: empty plain
                {"id": "locked", "title": "Locked", "plain": "Should never be written.", "steps": [], "topic": "Other", "unsure": False},  # not targeted
            ]
        }
        return "Sure! Here you go:\n```json\n" + json.dumps(items) + "\n```\n"

    def test_fenced_json_updates_targets_and_leaves_rules_and_reviewed_alone(self):
        self.write_pack({
            "alpha": entry(None, "unknown"),
            "locked": entry("Reviewed by hand.", "reviewed", "Locked", "Other"),
            "kept": entry("From the rules.", "rules", "Kept", "Drawing"),
        })
        with FakeServer(self.served_json()) as server:
            code = ai_author.run(["--app", "test", "--packs", self.packs, "--endpoint", server.url])
        self.assertEqual(code, 0)
        pack = self.read_pack()
        self.assertEqual(pack["entries"]["alpha"]["status"], "ai-unreviewed")
        self.assertEqual(pack["entries"]["alpha"]["title"], "Alpha thing")
        self.assertEqual(pack["entries"]["alpha"]["plain"], "Does the alpha thing for you.")
        self.assertEqual(pack["entries"]["alpha"]["topic"], "Drawing")
        self.assertEqual(pack["entries"]["alpha"]["steps"], ["Pick a start point"])
        # reviewed and rules entries are never overwritten
        self.assertEqual(pack["entries"]["locked"]["plain"], "Reviewed by hand.")
        self.assertEqual(pack["entries"]["locked"]["status"], "reviewed")
        self.assertEqual(pack["entries"]["kept"]["plain"], "From the rules.")
        self.assertEqual(pack["entries"]["kept"]["status"], "rules")
        # only the one target was asked about
        self.assertEqual(len(server.requests), 1)
        sent = json.dumps(server.requests[0])
        self.assertIn("alpha", sent)
        self.assertNotIn("locked", sent)

    def test_invalid_items_are_skipped_not_written(self):
        response = "```json\n" + json.dumps({"items": [
            {"id": "beta", "title": "Bad topic", "plain": "Nope.", "steps": [], "topic": "Nonsense", "unsure": False},
            {"id": "alpha", "title": "Alpha", "plain": "A fine explanation.", "steps": [], "topic": "Drawing", "unsure": True},
        ]}) + "\n```"
        self.write_pack({"alpha": entry(None, "unknown"), "beta": entry(None, "unknown")})
        with FakeServer(response) as server:
            code = ai_author.run(["--app", "test", "--packs", self.packs, "--endpoint", server.url])
        self.assertEqual(code, 0)
        pack = self.read_pack()
        self.assertEqual(pack["entries"]["alpha"]["status"], "ai-unreviewed")
        self.assertEqual(pack["entries"]["alpha"]["unsure"], True)
        self.assertIsNone(pack["entries"]["beta"]["plain"])
        self.assertEqual(pack["entries"]["beta"]["status"], "unknown")

    def test_connection_refused_exits_2_with_plain_message(self):
        # Port 1 is never listening; stands in for LM Studio being off.
        import io
        import contextlib
        err = io.StringIO()
        self.write_pack({"alpha": entry(None, "unknown")})
        with contextlib.redirect_stderr(err):
            code = ai_author.run(["--app", "test", "--packs", self.packs, "--endpoint", "http://127.0.0.1:1/v1"])
        self.assertEqual(code, 2)
        self.assertIn("isn't running at http://127.0.0.1:1/v1", err.getvalue())

    def test_dry_run_makes_no_request(self):
        import io
        import contextlib
        out = io.StringIO()
        self.write_pack({"alpha": entry(None, "unknown")})
        with FakeServer(self.served_json()) as server:
            with contextlib.redirect_stdout(out):
                code = ai_author.run(["--app", "test", "--packs", self.packs, "--endpoint", server.url, "--dry-run"])
            self.assertEqual(server.requests, [])
        self.assertEqual(code, 0)
        self.assertIn("alpha", out.getvalue())


if __name__ == "__main__":
    unittest.main()
