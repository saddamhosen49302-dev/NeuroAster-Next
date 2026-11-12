import numpy as np
import onnx
from onnx import helper, numpy_helper, TensorProto
import onnxruntime as ort

np.random.seed(42)

# ============================================================
# Small CNN: 8x8 grayscale -> Conv3x3 (1 filter) -> ReLU ->
#             Flatten(36) -> FC(36->4) -> 4 class logits
# ============================================================

# Random init (no training — pipeline test)
W_conv = np.random.randn(1, 1, 3, 3).astype(np.float32) * 0.3   # [out_c, in_c, kh, kw]
b_conv = np.zeros(1, dtype=np.float32)
W_fc   = np.random.randn(36, 4).astype(np.float32) * 0.2
b_fc   = np.zeros(4, dtype=np.float32)

print("=== Model architecture ===")
print(f"  W_conv: {W_conv.shape}  (1 out, 1 in, 3x3)")
print(f"  W_fc:   {W_fc.shape}    (36 -> 4)")
print(f"  Total params: {W_conv.size + b_conv.size + W_fc.size + b_fc.size}")

# Build ONNX graph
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

# Shape: input [1, 1, 8, 8] (batch=1, 1 channel, 8x8)
graph = helper.make_graph(
    nodes, "small_cnn",
    [helper.make_tensor_value_info("input", TensorProto.FLOAT, [1, 1, 8, 8])],
    [helper.make_tensor_value_info("logits", TensorProto.FLOAT, [1, 4])],
    initializers
)
model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 13)])
model.ir_version = 7
onnx.checker.check_model(model)
onnx.save(model, "examples/cnn_small.onnx")
print("\n=== Saved: examples/cnn_small.onnx ===")

# Verify with onnxruntime
sess = ort.InferenceSession("examples/cnn_small.onnx")

# Test 5 random 8x8 inputs
print("\n=== ONNX runtime inference (5 random inputs) ===")
test_inputs = []
for i in range(5):
    img = np.random.randn(1, 1, 8, 8).astype(np.float32)
    test_inputs.append(img)
    r = sess.run(None, {"input": img})
    logits = r[0][0]
    argmax = int(np.argmax(logits))
    print(f"  input[{i}]: logits=[{logits[0]:.4f}, {logits[1]:.4f}, {logits[2]:.4f}, {logits[3]:.4f}] argmax={argmax}")

# Also save weights for transpiler
print("\n=== Weights (for transpiler) ===")
print("W_conv =", W_conv.flatten().tolist())
print("b_conv =", b_conv.flatten().tolist())
print("W_fc   =", W_fc.flatten().tolist())
print("b_fc   =", b_fc.flatten().tolist())

# Save test inputs for Aster verification
np.save("examples/cnn_small_test_inputs.npy", np.array(test_inputs))

# Also save a deterministic single test
fixed_input = np.full((1, 1, 8, 8), 0.5, dtype=np.float32)
r = sess.run(None, {"input": fixed_input})
print("\n=== Fixed 8x8 (all 0.5) test ===")
print(f"  logits: [{r[0][0][0]:.6f}, {r[0][0][1]:.6f}, {r[0][0][2]:.6f}, {r[0][0][3]:.6f}]")
print(f"  argmax: {int(np.argmax(r[0][0]))}")
np.save("examples/cnn_small_fixed_input.npy", fixed_input)