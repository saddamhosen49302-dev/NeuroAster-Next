import csv
import re
from pathlib import Path
import numpy as np

def read_text_auto(path: Path) -> str:
    data = path.read_bytes()
    if data.startswith((b"\xff\xfe", b"\xfe\xff")):
        return data.decode("utf-16")
    return data.decode("utf-8-sig", errors="replace")

def sim_cycle_accurate_pool(rows: list[dict], flush_cycles: int = 4) -> list[int]:
    r_pix = r_w = 0
    r_v1 = r_clr1 = 0
    r_prod = 0
    r_v2 = r_clr2 = 0
    acc_out = 0
    acc_valid = 0
    pool_cnt = 0
    pool_max = 0
    pooled = []

    def mask32(x: int) -> int:
        x &= 0xFFFFFFFF
        return x - 0x100000000 if (x & 0x80000000) else x

    def mask16(x: int) -> int:
        x &= 0xFFFF
        return x - 0x10000 if (x & 0x8000) else x

    stream = [(int(r["in_valid"]), int(r["acc_clear"]), mask16(int(r["pixel_in"])), mask16(int(r["weight_in"]))) for r in rows]
    stream.extend([(0, 0, 0, 0)] * flush_cycles)

    for in_v, clr, pix, w in stream:
        if acc_valid:
            if pool_cnt == 0:
                pool_max = acc_out
                pool_cnt = 1
            elif pool_cnt == 3:
                pooled.append(acc_out if acc_out > pool_max else pool_max)
                pool_cnt = 0
            else:
                if acc_out > pool_max:
                    pool_max = acc_out
                pool_cnt += 1

        acc_valid = r_v2
        if r_v2:
            acc_out = mask32(r_prod) if r_clr2 else mask32(acc_out + r_prod)

        r_prod = mask32(r_pix * r_w)
        r_v2 = r_v1
        r_clr2 = r_clr1

        r_pix = pix
        r_w = w
        r_v1 = in_v
        r_clr1 = clr

    return pooled

sim_dir = Path("target/verilog_cnn_multi")
rows = list(csv.DictReader(read_text_auto(sim_dir / "mac_stim.csv").splitlines()))
ref_pool = sim_cycle_accurate_pool(rows, flush_cycles=8)

pat = re.compile(r"pool_out=(-?\d+)")
rtl_pool = [
    int(m.group(1))
    for line in read_text_auto(sim_dir / "sim_trace.log").splitlines()
    if (m := pat.search(line))
]

print(f"RTL count={len(rtl_pool)} | REF count={len(ref_pool)}")
n = min(len(rtl_pool), len(ref_pool))
diffs = [abs(rtl_pool[i] - ref_pool[i]) for i in range(n)]
for i in range(n):
    mark = "OK" if diffs[i] == 0 else "DIFF"
    print(f"[{i:2d}] RTL={rtl_pool[i]:8d} | REF={ref_pool[i]:8d} | diff={diffs[i]:6d} | {mark}")

if diffs:
    print(f"MAE={np.mean(diffs):.2f} | MAX_DIFF={np.max(diffs)}")

