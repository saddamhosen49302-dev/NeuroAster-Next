import re
import subprocess
from pathlib import Path
import numpy as np
import onnx

SCALE = 256.0
W_DEPTH = 108

def sim_verilog_pool_out(sim_dir: Path) -> list[tuple[int, int]]:
    proc = subprocess.run(
        ["vvp", "sim_chain.vvp"],
        cwd=sim_dir,
        capture_output=True,
        text=True,
        check=True,
    )
    rows = []
    pat = re.compile(r"t=(\d+)\s*\|\s*pool_valid=1\s+pool_out=(-?\d+)")
    for line in proc.stdout.splitlines():
        m = pat.search(line)
        if m:
            rows.append((int(m.group(1)), int(m.group(2))))
    return rows

def ref_fixed_point_pool_out(onnx_path: Path, n_cycles: int = 64, taps_per_win: int = 2, pool_win: int = 4) -> list[int]:
    m = onnx.load(str(onnx_path))
    init = {t.name: onnx.numpy_helper.to_array(t) for t in m.graph.initializer}
    w_q = np.clip(np.round(init["W_conv"].astype(np.float32) * SCALE), -32768, 32767).astype(np.int64).ravel()

    acc = 0
    acc_vals = []
    for i in range(n_cycles):
        acc_clear = (i % taps_per_win == 0)
        pixel_in = 400 + i * 12
        weight_in = int(w_q[i % W_DEPTH])
        prod = pixel_in * weight_in
        acc = prod if acc_clear else (acc + prod)
        if (i % taps_per_win) == (taps_per_win - 1):
            acc_vals.append(acc)

    pooled = []
    for j in range(0, len(acc_vals) - (pool_win - 1), pool_win):
        pooled.append(max(acc_vals[j:j + pool_win]))
    return pooled

def main():
    root = Path("C:/Users/hp/NeuroAster-Next")
    sim_dir = root / "target/verilog_cnn_multi"
    onnx_path = root / "examples/cnn_multi.onnx"

    rtl_rows = sim_verilog_pool_out(sim_dir)
    rtl_vals = [v for _, v in rtl_rows]
    ref_vals = ref_fixed_point_pool_out(onnx_path, n_cycles=64)

    print(f"RTL count={len(rtl_vals)} | REF count={len(ref_vals)}")
    print("RTL:", rtl_vals)
    print("REF:", ref_vals)

    # Check best lag (-2..+2) to separate pipeline latency from math mismatch
    for lag in range(-2, 3):
        pairs = []
        for idx, r_val in enumerate(rtl_vals):
            ref_idx = idx + lag
            if 0 <= ref_idx < len(ref_vals):
                pairs.append(abs(r_val - ref_vals[ref_idx]))
        if pairs:
            print(f"lag={lag:+d} -> n={len(pairs)}, MAE={np.mean(pairs):.2f}, MAX_DIFF={np.max(pairs)}")

if __name__ == "__main__":
    main()
