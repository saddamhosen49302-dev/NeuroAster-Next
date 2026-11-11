import numpy as np
import onnx
from onnx import helper, numpy_helper, TensorProto
import onnxruntime as ort

np.random.seed(42)

def sigmoid(x): return 1 / (1 + np.exp(-x))

# Train XOR MLP 2->4->1
W1 = np.random.randn(2, 4).astype(np.float32) * 0.5
b1 = np.zeros(4, dtype=np.float32)
W2 = np.random.randn(4, 1).astype(np.float32) * 0.5
b2 = np.zeros(1, dtype=np.float32)

X = np.array([[0,0],[0,1],[1,0],[1,1]], dtype=np.float32)
y = np.array([[0],[1],[1],[0]], dtype=np.float32)

lr = 0.5
for epoch in range(20000):
    h1_pre = X @ W1 + b1
    h1 = sigmoid(h1_pre)
    out_pre = h1 @ W2 + b2
    out = sigmoid(out_pre)
    d_out = (out - y) * out * (1 - out)
    d_h1 = (d_out @ W2.T) * h1 * (1 - h1)
    W2 -= (lr * h1.T @ d_out).astype(np.float32)
    b2 -= (lr * d_out.sum(axis=0)).astype(np.float32)
    W1 -= (lr * X.T @ d_h1).astype(np.float32)
    b1 -= (lr * d_h1.sum(axis=0)).astype(np.float32)

print("=== Trained model — Python values ===")
final = sigmoid(sigmoid(X @ W1 + b1) @ W2 + b2)
print("XOR outputs:", final.flatten())

# Build ONNX graph
nodes = [
    helper.make_node("MatMul", ["input", "W1"], ["h1_pre"]),
    helper.make_node("Add", ["h1_pre", "b1"], ["h1_pre_b"]),
    helper.make_node("Sigmoid", ["h1_pre_b"], ["h1"]),
    helper.make_node("MatMul", ["h1", "W2"], ["out_pre"]),
    helper.make_node("Add", ["out_pre", "b2"], ["out_pre_b"]),
    helper.make_node("Sigmoid", ["out_pre_b"], ["output"]),
]

initializers = [
    numpy_helper.from_array(W1, "W1"),
    numpy_helper.from_array(b1, "b1"),
    numpy_helper.from_array(W2, "W2"),
    numpy_helper.from_array(b2, "b2"),
]

graph = helper.make_graph(nodes, "xor",
    [helper.make_tensor_value_info("input", TensorProto.FLOAT, [1, 2])],
    [helper.make_tensor_value_info("output", TensorProto.FLOAT, [1, 1])],
    initializers
)
model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 13)])
model.ir_version = 7
onnx.checker.check_model(model)
onnx.save(model, "examples/xor.onnx")
print("\n=== ONNX model saved: examples/xor.onnx ===")

# Extract weights for Aster codegen
print("\n=== Weights (for Aster codegen) ===")
print("W1 =", W1.tolist())
print("b1 =", b1.tolist())
print("W2 =", W2.tolist())
print("b2 =", b2.tolist())

# Verify with onnxruntime (ground truth)
sess = ort.InferenceSession("examples/xor.onnx")
print("\n=== ONNX runtime inference ===")
for pair in [[0,0],[0,1],[1,0],[1,1]]:
    r = sess.run(None, {"input": np.array([pair], dtype=np.float32)})
    print(f"  {pair} -> {r[0][0][0]:.6f}")