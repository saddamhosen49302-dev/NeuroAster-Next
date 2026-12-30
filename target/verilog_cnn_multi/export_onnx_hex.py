from pathlib import Path
import numpy as np
import onnx

m = onnx.load("examples/cnn_multi.onnx")
init = {t.name: onnx.numpy_helper.to_array(t) for t in m.graph.initializer}

w = init["W_conv"].astype(np.float32)
b = init["b_conv"].astype(np.float32)

scale = 256.0
w_q = np.clip(np.round(w * scale), -32768, 32767).astype(np.int16).ravel()
b_q = np.clip(np.round(b * scale), -32768, 32767).astype(np.int16).ravel()

out = Path("target/verilog_cnn_multi")
out.mkdir(parents=True, exist_ok=True)

(out / "w_conv.hex").write_text("\n".join(f"{np.uint16(v):04x}" for v in w_q) + "\n", encoding="ascii")
(out / "b_conv.hex").write_text("\n".join(f"{np.uint16(v):04x}" for v in b_q) + "\n", encoding="ascii")

print(f"Wrote {len(w_q)} entries -> w_conv.hex, {len(b_q)} entries -> b_conv.hex")
print(f"W_conv range (float): {w.min():.6f} to {w.max():.6f}")
