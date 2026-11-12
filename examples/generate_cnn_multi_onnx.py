import numpy as np
import onnx
from onnx import helper, numpy_helper, TensorProto
import onnxruntime as ort

np.random.seed(42)

# ============================================================
# Multi-channel CNN: 8x8x3 input (NCHW) -> Conv3x3(3->4) -> ReLU
#                    -> Flatten(6*6*4=144) -> FC(144->4) -> Argmax
# ============================================================

W_conv = np.random.randn(4, 3, 3, 3).astype(np.float32) * 0.2   # [out_c, in_c, kh, kw]
b_conv = np.zeros(4, dtype=np.float32)
W_fc   = np.random.randn(144, 4).astype(np.float32) * 0.1
b_fc   = np.zeros(4, dtype=np.float32)

print("=== Model architecture (multi-channel) ===")
print(f"  W_conv: {W_conv.shape}  (4 out, 3 in, 3x3)")
print(f"  W_fc:   {W_fc.shape}    (144 -> 4)")
print(f"  Total params: {W_conv.size + b_conv.size + W_fc.size + b_fc.size}")

nodes = [
    helper.make_node("Conv", ["input", "W_conv", "b_conv"], ["conv_out"],
                     kernel_shape=[3, 3], pads=[0, 0, 0, 0], strides=[1, 1]),
    helper.make_node("Relu", ["conv_out"], ["conv_relu"]),
    helper.make_node("Flatten", ["conv_relu"], ["flat"], axis=1),
    helper.make_node("MatMul", ["flat", "W_fc"], ["fc_pre"]),
    helper.make_node("Add", ["fc_pre", "b_fc"], ["logits"]),
]

initializers = [
    numpy_helper.from_array(W_conv, "W_conv"),
    numpy_helper.from_array(b_conv, "b_conv"),
    numpy_helper.from_array(W_fc, "W_fc"),
    numpy_helper.from_array(b_fc, "b_fc"),
]

# Input: NCHW [1, 3, 8, 8]
graph = helper.make_graph(
    nodes, "multi_channel_cnn",
    [helper.make_tensor_value_info("input", TensorProto.FLOAT, [1, 3, 8, 8])],
    [helper.make_tensor_value_info("logits", TensorProto.FLOAT, [1, 4])],
    initializers
)
model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 13)])
model.ir_version = 7
onnx.checker.check_model(model)
onnx.save(model, "examples/cnn_multi.onnx")
print("\n=== Saved: examples/cnn_multi.onnx ===")

# Verify
sess = ort.InferenceSession("examples/cnn_multi.onnx")
fixed_input = np.full((1, 3, 8, 8), 0.5, dtype=np.float32)
r = sess.run(None, {"input": fixed_input})
print("\n=== Fixed 8x8x3 (all 0.5) test ===")
print(f"  logits: [{r[0][0][0]:.6f}, {r[0][0][1]:.6f}, {r[0][0][2]:.6f}, {r[0][0][3]:.6f}]")
print(f"  argmax: {int(np.argmax(r[0][0]))}")
print("\n  First 10 conv outputs (for transpiler verification):")
# For debugging: manually compute conv output[0,0,0,0] and [0,1,0,0]
conv_manual = W_conv[0,0,0,0] * 0.5 * 9 + W_conv[0,1,0,0] * 0.5 * 9 + W_conv[0,2,0,0] * 0.5 * 9 + b_conv[0]
conv_manual = max(0.0, conv_manual)
print(f"    conv_out[ch=0, y=0, x=0] (manual) = {conv_manual:.6f}")
np.save("examples/cnn_multi_fixed_input.npy", fixed_input)