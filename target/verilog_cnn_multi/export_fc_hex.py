from pathlib import Path
import numpy as np
import onnx
from onnx import numpy_helper

ONNX_PATH = Path("examples/cnn_multi.onnx")
OUT_DIR = Path("target/verilog_cnn_multi")
SCALE = 256.0  # Q7.8 signed int16 (matches w_conv.hex / b_conv.hex)

def to_q78_hex(arr: np.ndarray, out_path: Path) -> tuple[int, float, float]:
    flat = arr.astype(np.float32).ravel()
    q = np.clip(np.round(flat * SCALE), -32768, 32767).astype(np.int16)
    with out_path.open("w", encoding="ascii", newline="\n") as f:
        for v in q:
            u16 = int(v) & 0xFFFF
            f.write(f"{u16:04x}\n")
    return len(q), float(flat.min()), float(flat.max())

def main():
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    m = onnx.load(str(ONNX_PATH))
    init = {t.name: numpy_helper.to_array(t) for t in m.graph.initializer}

    if "W_fc" not in init or "b_fc" not in init:
        raise KeyError(f"Expected W_fc and b_fc in ONNX initializers. Found: {list(init.keys())}")

    w_fc = init["W_fc"]
    b_fc = init["b_fc"]
    print(f"W_fc shape={w_fc.shape}, b_fc shape={b_fc.shape}")

    n_w, w_min, w_max = to_q78_hex(w_fc, OUT_DIR / "w_fc.hex")
    n_b, b_min, b_max = to_q78_hex(b_fc, OUT_DIR / "b_fc.hex")

    print(f"Wrote {n_w} entries -> w_fc.hex (float range: {w_min:.6f} to {w_max:.6f})")
    print(f"Wrote {n_b} entries -> b_fc.hex (float range: {b_min:.6f} to {b_max:.6f})")

if __name__ == "__main__":
    main()
