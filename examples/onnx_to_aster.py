import onnx
from onnx import numpy_helper

def extract_weights(model_path):
    model = onnx.load(model_path)
    init_dict = {i.name: numpy_helper.to_array(i) for i in model.graph.initializer}
    pairs = []
    cur_w = None
    for node in model.graph.node:
        if node.op_type == "MatMul":
            cur_w = init_dict[node.input[1]]
        elif node.op_type == "Add" and cur_w is not None:
            cur_b = init_dict[node.input[1]]
            pairs.append((cur_w.tolist(), cur_b.tolist()))
            cur_w = None
    return pairs

def emit_aster(pairs, output_path):
    (W1, b1), (W2, b2) = pairs
    n_hidden = len(b1)
    lines = []
    lines.append('extern "C" {')
    lines.append('    fn exp(x: float) -> float;')
    lines.append('}')
    lines.append('')
    lines.append('fn sigmoid(x: float) -> float {')
    lines.append('    return 1.0 / (1.0 + exp(0.0 - x));')
    lines.append('}')
    lines.append('')
    lines.append('// Auto-generated from examples/xor.onnx')
    lines.append('// Architecture: 2 -> %d -> 1 MLP with sigmoid activation' % n_hidden)
    lines.append('fn forward(x0: float, x1: float) -> float {')
    for i in range(n_hidden):
        w0 = repr(float(W1[0][i]))
        w1 = repr(float(W1[1][i]))
        bias = float(b1[i])
        bias_term = ('- %.17g' % abs(bias)) if bias < 0 else ('+ %.17g' % bias)
        lines.append('    let h%d_pre: float = %s * x0 + %s * x1 %s;' % (i, w0, w1, bias_term))
        lines.append('    let h%d: float = sigmoid(h%d_pre);' % (i, i))
    parts = []
    for i in range(n_hidden):
        w = repr(float(W2[i][0]))
        parts.append('%s * h%d' % (w, i))
    out_pre = ' + '.join(parts)
    b2_val = float(b2[0])
    b2_term = ('- %.17g' % abs(b2_val)) if b2_val < 0 else ('+ %.17g' % b2_val)
    lines.append('    let out_pre: float = %s %s;' % (out_pre, b2_term))
    lines.append('    return sigmoid(out_pre);')
    lines.append('}')
    lines.append('')
    lines.append('fn main() -> int {')
    lines.append('    print_int(8200);')
    lines.append('    print_float(forward(0.0, 0.0));')
    lines.append('    print_float(forward(0.0, 1.0));')
    lines.append('    print_float(forward(1.0, 0.0));')
    lines.append('    print_float(forward(1.0, 1.0));')
    lines.append('    print_int(8201);')
    lines.append('    return 0;')
    lines.append('}')
    with open(output_path, 'w') as f:
        f.write('\n'.join(lines) + '\n')
    print('Generated: ' + output_path)

if __name__ == '__main__':
    pairs = extract_weights('examples/xor.onnx')
    print('Extracted %d layer(s) from examples/xor.onnx' % len(pairs))
    emit_aster(pairs, 'examples/xor_from_onnx.ast')