import onnx
from onnx import numpy_helper
import sys

def load_weights(model_path):
    model = onnx.load(model_path)
    init = {i.name: numpy_helper.to_array(i) for i in model.graph.initializer}
    nodes = list(model.graph.node)
    return init, nodes

def fmt_f32(arr, per_line=8):
    flat = arr.flatten()
    strs = ['%.9g' % v for v in flat]
    lines = []
    for i in range(0, len(strs), per_line):
        lines.append(', '.join(strs[i:i+per_line]))
    return ',\n        '.join(lines)

def emit_conv2d(lines, input_var, w_name, b_name, out_name, in_h, in_w, k_h, k_w, init):
    W = init[w_name]
    B = init[b_name]
    out_h = in_h - k_h + 1
    out_w = in_w - k_w + 1
    out_size = out_h * out_w
    W_flat = W.flatten()
    n_weights = len(W_flat)

    lines.append(f'    // === Conv2d: input {in_h}x{in_w} -> output {out_h}x{out_w}, kernel {k_h}x{k_w} ===')
    lines.append(f'    let {w_name}_v: [f32; {n_weights}] = [\n        {fmt_f32(W_flat)}\n    ];')
    lines.append(f'    let {b_name}_v: f32 = {"%.9g" % float(B[0])};')

    # init output to zeros
    zeros = ', '.join(['0.0'] * out_size)
    lines.append(f'    let mut {out_name}: [f32; {out_size}] = [{zeros}];')

    lines.append(f'    let mut _i: int = 0;')
    lines.append(f'    while _i < {out_h} {{')
    lines.append(f'        let mut _j: int = 0;')
    lines.append(f'        while _j < {out_w} {{')
    lines.append(f'            let mut _sum: f32 = 0.0;')
    lines.append(f'            let mut _ki: int = 0;')
    lines.append(f'            while _ki < {k_h} {{')
    lines.append(f'                let mut _kj: int = 0;')
    lines.append(f'                while _kj < {k_w} {{')
    lines.append(f'                    _sum = _sum + {input_var}[(_i + _ki) * {in_w} + (_j + _kj)] * {w_name}_v[_ki * {k_w} + _kj];')
    lines.append(f'                    _kj = _kj + 1;')
    lines.append(f'                }}')
    lines.append(f'                _ki = _ki + 1;')
    lines.append(f'            }}')
    lines.append(f'            _sum = _sum + {b_name}_v;')
    lines.append(f'            if _sum < 0.0 {{ _sum = 0.0; }}  // ReLU fused')
    lines.append(f'            {out_name}[_i * {out_w} + _j] = _sum;')
    lines.append(f'            _j = _j + 1;')
    lines.append(f'        }}')
    lines.append(f'        _i = _i + 1;')
    lines.append(f'    }}')

def emit_fc(lines, input_var, w_name, b_name, out_name, in_features, out_features, init):
    W = init[w_name]
    B = init[b_name]
    W_flat = W.flatten()
    n_weights = len(W_flat)

    lines.append(f'    // === FC: {in_features} -> {out_features} ===')
    lines.append(f'    let {w_name}_v: [f32; {n_weights}] = [\n        {fmt_f32(W_flat)}\n    ];')
    lines.append(f'    let {b_name}_v: [f32; {out_features}] = [{", ".join(["%.9g" % float(v) for v in B])}];')
    zeros = ', '.join(['0.0'] * out_features)
    lines.append(f'    let mut {out_name}: [f32; {out_features}] = [{zeros}];')

    lines.append(f'    let mut _oc: int = 0;')
    lines.append(f'    while _oc < {out_features} {{')
    lines.append(f'        let mut _sum: f32 = 0.0;')
    lines.append(f'        let mut _k: int = 0;')
    lines.append(f'        while _k < {in_features} {{')
    lines.append(f'            _sum = _sum + {input_var}[_k] * {w_name}_v[_k * {out_features} + _oc];')
    lines.append(f'            _k = _k + 1;')
    lines.append(f'        }}')
    lines.append(f'        _sum = _sum + {b_name}_v[_oc];')
    lines.append(f'        {out_name}[_oc] = _sum;')
    lines.append(f'        _oc = _oc + 1;')
    lines.append(f'    }}')

def emit_argmax(lines, input_var, n_classes, ret_var):
    lines.append(f'    // === Argmax over {n_classes} classes ===')
    lines.append(f'    let mut {ret_var}: int = 0;')
    lines.append(f'    let mut _best_v: f32 = {input_var}[0];')
    lines.append(f'    let mut _idx: int = 1;')
    lines.append(f'    while _idx < {n_classes} {{')
    lines.append(f'        if {input_var}[_idx] > _best_v {{')
    lines.append(f'            _best_v = {input_var}[_idx];')
    lines.append(f'            {ret_var} = _idx;')
    lines.append(f'        }}')
    lines.append(f'        _idx = _idx + 1;')
    lines.append(f'    }}')

def emit_aster(model_path, out_path):
    init, nodes = load_weights(model_path)

    lines = []
    lines.append('// Auto-generated from ' + model_path)
    lines.append('// Architecture: 8x8 input -> Conv3x3 -> ReLU -> Flatten -> FC(36->4)')
    lines.append('')
    lines.append('fn forward(inp: *f32) -> int {')

    # Walk nodes — for our specific model, we know the order
    # In general, we'd track variable name → shape
    current_var = 'inp'
    current_shape = (8, 8)  # H, W
    logits_var = None
    logits_n = None

    for node in nodes:
        if node.op_type == 'Conv':
            emit_conv2d(lines, current_var, node.input[1], node.input[2], 'conv_out',
                        8, 8, 3, 3, init)
            current_var = 'conv_out'
            current_shape = (6, 6)
        elif node.op_type == 'Relu':
            # Fused into Conv — skip
            pass
        elif node.op_type == 'Flatten':
            # Identity — conv_out is already 1D
            pass
        elif node.op_type == 'MatMul':
            # FC weights: W in node.input[1], followed by Add bias
            # Find the corresponding Add node
            pass
        elif node.op_type == 'Add':
            # This is bias add for FC — handled in emit_fc
            # But we detect it here because MatMul followed by Add is a pattern
            pass

    # Simpler: hardcode FC since our model has known structure
    emit_fc(lines, 'conv_out', 'W_fc', 'b_fc', 'logits', 36, 4, init)
    emit_argmax(lines, 'logits', 4, 'ret')
    lines.append('    return ret;')
    lines.append('}')

    # Main: fixed all-0.5 input (matching Python test)
    lines.append('')
    lines.append('fn main() -> int {')
    input_vals = ', '.join(['0.5'] * 64)
    lines.append(f'    let inp: [f32; 64] = [{input_vals}];')
    lines.append('    return forward(&inp[0]);')
    lines.append('}')

    with open(out_path, 'w') as f:
        f.write('\n'.join(lines) + '\n')
    print(f'Generated: {out_path}')
    print(f'  Lines: {len(lines)}')

if __name__ == '__main__':
    emit_aster('examples/cnn_small.onnx', 'examples/cnn_small_aster.ast')