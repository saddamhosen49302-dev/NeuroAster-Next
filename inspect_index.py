import json
from pathlib import Path

p = Path("packages/registry.jsonl")
rows = [json.loads(line) for line in p.open(encoding="utf-8") if line.strip()]
print("Total:", len(rows))
latest = sorted(rows, key=lambda r: r.get("mtime_ms", 0), reverse=True)[:15]
for r in latest:
    print(r.get("mtime_ms"), r.get("rel_path"))
