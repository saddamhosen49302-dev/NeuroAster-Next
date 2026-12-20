import json, os
from pathlib import Path

root = Path(r"C:\Users\hp\NeuroAster-Next")
roots = [root / d for d in ("packages", "packages_pool_30k", "asterpkg", ".asterpkg") if (root / d).exists()]
out_dir = root / "packages"
out_dir.mkdir(exist_ok=True)
jsonl_path = out_dir / "registry.jsonl"
json_path = out_dir / "registry.json"
skip = {jsonl_path.resolve(), json_path.resolve()}

count = 0
with open(jsonl_path, "w", encoding="utf-8") as jf:
    for base in roots:
        for dirpath, _, filenames in os.walk(base):
            for fn in filenames:
                p = Path(dirpath) / fn
                if p.resolve() in skip:
                    continue
                st = p.stat()
                rec = {
                    "name": p.stem,
                    "ext": p.suffix.lower(),
                    "rel_path": p.relative_to(root).as_posix(),
                    "size": st.st_size,
                    "mtime_ms": int(st.st_mtime * 1000),
                }
                jf.write(json.dumps(rec, ensure_ascii=False) + "\n")
                count += 1

with open(jsonl_path, "r", encoding="utf-8") as src, open(json_path, "w", encoding="utf-8") as dst:
    dst.write(f'{{"version":"0.1.0-alpha","milestone":60,"count":{count},"packages":[')
    first = True
    for line in src:
        line = line.strip()
        if not line:
            continue
        if not first:
            dst.write(",")
        dst.write(line)
        first = False
    dst.write("]}")

print(f"OK: {count} entries -> {json_path}")
