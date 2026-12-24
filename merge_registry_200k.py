import json, os
from pathlib import Path

root = Path(r"C:\Users\hp\NeuroAster-Next")
idx_path = root / "registry" / "index.json"
stats_path = root / "registry" / "stats.json"

data = json.loads(idx_path.read_text(encoding="utf-8", errors="ignore"))
entries = data.get("entries", [])
seen = {e.get("name") for e in entries if isinstance(e, dict)}

extra_roots = [
    ("packages_win_lnx_and_stm_20k", "win_lnx_stm"),
    ("packages_extra_10k", "extra_10k"),
    ("packages_py_bridge_30k", "py_bridge"),
    ("packages_avr_3k", "avr_3k"),
    ("registry/libs_extra_20k", "libs_extra_20k"),
]

added = 0
for rel, tag in extra_roots:
    base = root / rel
    if not base.exists():
        continue
    for dirpath, _, filenames in os.walk(base):
        for fn in filenames:
            p = Path(dirpath) / fn
            name = p.stem
            if name in seen:
                continue
            seen.add(name)
            low = p.as_posix().lower()
            entries.append({
                "name": name,
                "category": tag,
                "rel_path": p.relative_to(root).as_posix(),
                "backends": {
                    "avr": "avr" in low or "stm" in low,
                    "plc": "plc" in low,
                    "wasm": "wasm" in low or "web" in low,
                    "llvm": True,
                    "verilog": "verilog" in low or "fpga" in low or "8085" in low,
                },
            })
            added += 1

data["entries"] = entries
total = len(entries)
data["stats"] = {
    "total_libraries": total,
    "avr_count": sum(1 for e in entries if e.get("backends", {}).get("avr")),
    "plc_count": sum(1 for e in entries if e.get("backends", {}).get("plc")),
    "wasm_count": sum(1 for e in entries if e.get("backends", {}).get("wasm")),
    "llvm_count": total,
    "verilog_count": sum(1 for e in entries if e.get("backends", {}).get("verilog")),
}

idx_path.write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")
stats_path.write_text(json.dumps(data["stats"], indent=2), encoding="utf-8")
print(f"Added: {added}, Total entries: {total}")
