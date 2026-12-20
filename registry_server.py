import json
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlparse

ROOT = Path(r"C:\Users\hp\NeuroAster-Next")
REG_JSONL = ROOT / "packages" / "registry.jsonl"
ITEMS = [json.loads(line) for line in REG_JSONL.open(encoding="utf-8") if line.strip()]
LATEST = sorted(ITEMS, key=lambda r: r.get("mtime_ms", 0), reverse=True)

class RegistryHandler(SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(ROOT), **kwargs)

    def _send_json(self, payload, status=200):
        raw = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def do_GET(self):
        parsed = urlparse(self.path)
        if parsed.path == "/registry/latest":
            limit = int(parse_qs(parsed.query).get("limit", ["20"])[0])
            return self._send_json({"version": "0.1.0-alpha60", "count": len(LATEST), "items": LATEST[:limit]})
        if parsed.path == "/registry/search":
            q = parse_qs(parsed.query).get("q", [""])[0].lower()
            hits = [r for r in ITEMS if q in r.get("rel_path", "").lower()][:50]
            return self._send_json({"query": q, "count": len(hits), "items": hits})
        return super().do_GET()

print("Serving NeuroAster registry on http://127.0.0.1:7878")
ThreadingHTTPServer(("127.0.0.1", 7878), RegistryHandler).serve_forever()
