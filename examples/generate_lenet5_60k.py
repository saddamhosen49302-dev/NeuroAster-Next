import numpy as np
import onnx
from onnx import helper, numpy_helper, TensorProto
import onnxruntime as ort

np.random.seed(42)

# LeNet-5-style: 32x32x3 -> Conv(3->16,5x5) -> Pool -> Conv(16->92,5x5) -> Pool -> FC(2300->10)
W1 = np.random.randn(16, 3, 5, 5).astype(np.float32) * 0.2
B1 = np.zeros(16, dtype=np.float32)
W2 = np.random.randn(92, 16, 5, 5).astype(np.float32) * 0.1
B2 = np.zeros(92, dtype=np.float32)
W_fc = np.random.randn(2300, 10).astype(np.float32) * 0.05
B_fc = np.zeros(10, dtype=np.float32)

n_params = W1.size + B1.size + W2.size + B2.size + W_fc.size + B_fc.size
print("Params: %d" % n_params)
print("  W1:   %s" % (W1.shape,))
print("  W2:   %s" % (W2.shape,))
print("  W_fc: %s" % (W_fc.shape,))
print("  f32 weights: %.1f KB" % ((n_params * 4) / 1024))
print("  int8 weights: %.1f KB" % ((n_params * 1) / 1024))

nodes = [
    helper.make_node("Conv", ["input", "W1", "B1"], ["c1"],
                     kernel_shape=[5,5], pads=[0,0,0,0], strides=[1,1]),
    helper.make_node("Relu", ["c1"], ["r1"]),
    helper.make_node("MaxPool", ["r1"], ["p1"],
                     kernel_shape=[2,2], strides=[2,2], pads=[0,0,0,0]),
    helper.make_node("Conv", ["p1", "W2", "B2"], ["c2"],
                     kernel_shape=[5,5], pads=[0,0,0,0], strides=[1,1]),
    helper.make_node("Relu", ["c2"], ["r2"]),
    helper.make_node("MaxPool", ["r2"], ["p2"],
                     kernel_shape=[2,2], strides=[2,2], pads=[0,0,0,0]),
    helper.make_node("Flatten", ["p2"], ["flat"], axis=1),
    helper.make_node("MatMul", ["flat", "W_fc"], ["fc_pre"]),
    helper.make_node("Add", ["fc_pre", "B_fc"], ["logits"]),
]

initializers = [
    numpy_helper.from_array(W1, "W1"), numpy_helper.from_array(B1, "B1"),
    numpy_helper.from_array(W2, "W2"), numpy_helper.from_array(B2, "B2"),
    numpy_helper.from_array(W_fc, "W_fc"), numpy_helper.from_array(B_fc, "B_fc"),
]

graph = helper.make_graph(
    nodes, "lenet5_60k",
    [helper.make_tensor_value_info("input", TensorProto.FLOAT, [1, 3, 32, 32])],
    [helper.make_tensor_value_info("logits", TensorProto.FLOAT, [1, 10])],
    initializers
)
model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 13)])
model.ir_version = 7
onnx.checker.check_model(model)
onnx.save(model, "examples/lenet5_60k.onnx")
print("\nSaved: examples/lenet5_60k.onnx (%d bytes)" % len(open("examples/lenet5_60k.onnx", "rb").read()))

# Verify
sess = ort.InferenceSession("examples/lenet5_60k.onnx")
fixed_input = np.full((1, 3, 32, 32), 0.5, dtype=np.float32)
r = sess.run(None, {"input": fixed_input})
print("\nPython ONNX argmax: %d" % int(np.argmax(r[0][0])))