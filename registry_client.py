import csv
import json
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any


class AsterRegistryClient:
    def __init__(self, base_url: str = "http://127.0.0.1:7878", timeout: float = 10.0):
        self.base_url = base_url.rstrip("/")
        self.timeout = timeout

    def search(
        self,
        query: str = "",
        backend: str = "all",
        limit: int = 100,
    ) -> dict[str, Any]:
        params = {
            "q": query,
            "backend": backend or "all",
            "limit": str(max(1, limit)),
        }
        url = f"{self.base_url}/api/search?{urllib.parse.urlencode(params)}"
        with urllib.request.urlopen(url, timeout=self.timeout) as resp:
            raw = resp.read().decode("utf-8")
            return json.loads(raw)

    def stats(self) -> dict[str, Any]:
        url = f"{self.base_url}/api/stats"
        with urllib.request.urlopen(url, timeout=self.timeout) as resp:
            raw = resp.read().decode("utf-8")
            return json.loads(raw)


def filter_and_summarize(
    payload: dict[str, Any], required_primitive: str | None = None
) -> list[dict[str, Any]]:
    results = payload.get("results", [])
    processed: list[dict[str, Any]] = []

    for item in results:
        prims = item.get("primitives", [])
        if required_primitive and required_primitive not in prims:
            continue

        mask = int(item.get("backend_mask", 0))
        processed.append({
            "id": item.get("id"),
            "name": item.get("name"),
            "category": item.get("category"),
            "mask_bits": f"{mask:05b}",
            "primitives": ", ".join(prims),
            "est_flash_bytes": item.get("est_flash_bytes", 0),
            "est_lut_count": item.get("est_lut_count", 0),
            "rel_path": item.get("rel_path", ""),
        })

    return processed


def export_to_csv(rows: list[dict[str, Any]], out_file: Path) -> None:
    out_file.parent.mkdir(parents=True, exist_ok=True)
    fieldnames = [
        "id",
        "name",
        "category",
        "mask_bits",
        "primitives",
        "est_flash_bytes",
        "est_lut_count",
        "rel_path",
    ]
    with out_file.open("w", newline="", encoding="utf-8") as f:
        writer = csv.DictWriter(f, fieldnames=fieldnames)
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    client = AsterRegistryClient("http://127.0.0.1:7878")

    try:
        server_stats = client.stats()
        print(
            f"Server Stats -> Total: {server_stats.get('total_libraries')} | "
            f"AVR: {server_stats.get('avr_count')} | "
            f"PLC: {server_stats.get('plc_count')} | "
            f"WASM: {server_stats.get('wasm_count')} | "
            f"LLVM: {server_stats.get('llvm_count')} | "
            f"Verilog: {server_stats.get('verilog_count')}"
        )

        payload = client.search(query="stm32", backend="verilog", limit=50)
        print(
            f"Query '{payload.get('query')}' [backend={payload.get('backend_filter')}] -> "
            f"Matched: {payload.get('matched_count')} | Returned: {payload.get('returned_count')}"
        )

        rows = filter_and_summarize(payload, required_primitive="snn_step")
        print(f"Filtered with primitive 'snn_step': {len(rows)} items")

        for r in rows[:10]:
            print(
                f"  [{r['mask_bits']}] {r['name']} | cat={r['category']} | "
                f"flash={r['est_flash_bytes']}B | lut={r['est_lut_count']}"
            )

        csv_path = Path(r"C:\Users\hp\NeuroAster-Next\registry\stm32_verilog_snn.csv")
        export_to_csv(rows, csv_path)
        print(f"Saved CSV report to: {csv_path}")

    except Exception as exc:
        print(f"Error connecting to aster_registry_web: {exc}")
        print("Ensure target\\release\\aster_registry_web.exe is running on 127.0.0.1:7878.")
