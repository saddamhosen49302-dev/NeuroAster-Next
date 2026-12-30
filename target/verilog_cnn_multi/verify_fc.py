import re
import subprocess
from pathlib import Path
import numpy as np
import onnx
from onnx import numpy_helper

SCALE = 256.0
SHIFT = 8

def main():
    onnx_path = Path("examples/cnn_multi.onnx")
    sim_dir = Path("target/verilog_cnn_multi")

    # 1. Load ONNX W_fc (144, 4) and b_fc (4,) in Q7.8 int16
    m = onnx.load(str(onnx_path))
    init = {t.name: numpy_helper.to_array(t) for t in m.graph.initializer}
    w_q = np.clip(np.round(init["W_fc"].astype(np.float32) * SCALE), -32768, 32767).astype(np.int64)
    b_q = np.clip(np.round(init["b_fc"].astype(np.float32) * SCALE), -32768, 32767).astype(np.int64)

    # 2. Same stimulus as tb_fc_144x4.v
    x = np.array([100 + i * 2 for i in range(144)], dtype=np.int64)

    # 3. Exact RTL arithmetic: sum(x * w) + (b <<< SHIFT), then arithmetic >>> SHIFT
    acc = x @ w_q  # shape (4,)
    ref = (acc + (b_q << SHIFT)) >> SHIFT
    ref_list = [int(v) for v in ref]

    # 4. Run vvp and parse FC OUT
    proc = subprocess.run(["vvp", "sim_fc.vvp"], cwd=sim_dir, capture_output=True, text=True, check=True)
    m_out = re.search(r"FC OUT:\s*\[([^\]]+)\]", proc.stdout)
    if not m_out:
        raise RuntimeError(f"Could not parse FC OUT from vvp:\n{proc.stdout}")
    rtl_list = [int(s.strip()) for s in m_out.group(1).split(",")]

    diffs = [abs(r - e) for r, e in zip(rtl_list, ref_list)]
    print(f"RTL: {rtl_list}")
    print(f"REF: {ref_list}")
    print(f"DIFF: {diffs} | MAX_DIFF={max(diffs)}")
    print("STATUS:", "PASS (bit-exact)" if max(diffs) == 0 else "MISMATCH")

if __name__ == "__main__":
    main()
