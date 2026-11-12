import numpy as np
import onnx
from onnx import helper, numpy_helper, TensorProto
import onnxruntime as ort

np.random.seed(42)

# ============================================================
# LeNet-style CNN:
#   3ch x 8x8 input -> Conv3x3(3->4) + ReLU -> MaxPool2x2 -> [4,3,3]
#                   -> Flatten(36) -> FC(36->4) -> Argmax
# ============================================================

W_conv = np.random.randn(4, 3, 3, 3).astype(np.float32) * 0.3
b_conv = np.zeros(4, dtype=np.float32)
W_fc = np.random.randn(36, 4).astype(np.float32) * 0.2
b_fc = np.zeros(4, dtype=np.float32)

print("=== Model architecture: Conv -> ReLU -> MaxPool -> FC ===")
print(f"  W_conv: {W_conv.shape}  (4 out, 3 in, 3x3)")
print(f"  Conv out: 4ch x 6x6 = [1, 4, 6, 6]")
print(f"  MaxPool 2x2 stride 2: [1, 4, 3, 3] = 36")
print(f"  W_fc:   {W_fc.shape}    (36 -> 4)")
print(f"  Total params: {W_conv.size + b_conv.size + W_fc.size + b_fc.size}")

nodes = [
    helper.make_node("Conv", ["input", "W_conv", "b_conv"], ["conv_out"],
                     kernel_shape=[3, 3], pads=[0, 0, 0, 0], strides=[1, 1]),
    helper.make_node("Relu", ["conv_out"], ["conv_relu"]),
    helper.make_node("MaxPool", ["conv_relu"], ["pool_out"],
                     kernel_shape=[2, 2], strides=[2, 2], pads=[0, 0, 0, 0]),
    helper.make_node("Flatten", ["pool_out"], ["flat"], axis=1),
    helper.make_node("MatMul", ["flat", "W_fc"], ["fc_pre"]),
    helper.make_node("Add", ["fc_pre", "b_fc"], ["logits"]),
]

initializers = [
    numpy_helper.from_array(W_conv, "W_conv"),
    numpy_helper.from_array(b_conv, "b_conv"),
    numpy_helper.from_array(W_fc, "W_fc"),
    numpy_helper.from_array(b_fc, "b_fc"),
]

graph = helper.make_graph(
    nodes, "lenet_small",
    [helper.make_tensor_value_info("input", TensorProto.FLOAT, [1, 3, 8, 8])],
    [helper.make_tensor_value_info("logits", TensorProto.FLOAT, [1, 4])],
    initializers
)
model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 13)])
model.ir_version = 7
onnx.checker.check_model(model)
onnx.save(model, "examples/cnn_maxpool.onnx")
print("\n=== Saved: examples/cnn_maxpool.onnx ===")

# Verify
sess = ort.InferenceSession("examples/cnn_maxpool.onnx")
fixed_input = np.full((1, 3, 8, 8), 0.5, dtype=np.float32)
r = sess.run(None, {"input": fixed_input})
print("\n=== Fixed 8x8x3 (all 0.5) test ===")
print(f"  logits: [{r[0][0][0]:.6f}, {r[0][0][1]:.6f}, {r[0][0][2]:.6f}, {r[0][0][3]:.6f}]")
print(f"  argmax: {int(np.argmax(r[0][0]))}")

# Also verify intermediate pool output for debugging
# Run just up to MaxPool by using separate session
sess2 = ort.InferenceSession("examples/cnn_maxpool.onnx")
# Access intermediate via output name not directly, but can add output temporarily
# Skip — just trust Python

np.save("examples/cnn_maxpool_fixed_input.npy", fixed_input)