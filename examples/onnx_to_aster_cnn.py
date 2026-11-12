import onnx
from onnx import numpy_helper
import sys

def load_weights(model_path):
    model = onnx.load(model_path)
    init = {i.name: numpy_helper.to_array(i) for i in model.graph.initializer}
    return init, list(model.graph.node)

def fmt_f32(arr, per_line=8):
    flat = arr.flatten()
    strs = ['%.9g' % float(v) for v in flat]
    lines = []
    for i in range(0, len(strs), per_line):
        lines.append(', '.join(strs[i:i+per_line]))
    return ',\n        '.join(lines)

def emit_conv2d(lines, input_var, w_name, b_name, out_name,
                in_c, in_h, in_w, out_c, k_h, k_w, init):
    W = init[w_name]
    B = init[b_name]
    out_h = in_h - k_h + 1
    out_w = in_w - k_w + 1
    out_size = out_c * out_h * out_w
    W_flat = W.flatten()
    n_weights = len(W_flat)
    weight_stride = in_c * k_h * k_w
    kernel_stride = k_h * k_w

    lines.append(f'    // === Conv2d: {in_c}x{in_h}x{in_w} -> {out_c}x{out_h}x{out_w}, kernel {k_h}x{k_w} ===')
    lines.append(f'    let {w_name}_v: [f32; {n_weights}] = [\n        {fmt_f32(W_flat)}\n    ];')
    bias_str = ', '.join('%.9g' % float(v) for v in B)
    lines.append(f'    let {b_name}_v: [f32; {out_c}] = [{bias_str}];')
    zeros = ', '.join(['0.0'] * out_size)
    lines.append(f'    let mut {out_name}: [f32; {out_size}] = [{zeros}];')

    lines.append(f'    let mut _oc: int = 0;')
    lines.append(f'    while _oc < {out_c} {{')
    lines.append(f'        let mut _i: int = 0;')
    lines.append(f'        while _i < {out_h} {{')
    lines.append(f'            let mut _j: int = 0;')
    lines.append(f'            while _j < {out_w} {{')
    lines.append(f'                let mut _sum: f32 = 0.0;')
    lines.append(f'                let mut _ic: int = 0;')
    lines.append(f'                while _ic < {in_c} {{')
    lines.append(f'                    let mut _ki: int = 0;')
    lines.append(f'                    while _ki < {k_h} {{')
    lines.append(f'                        let mut _kj: int = 0;')
    lines.append(f'                        while _kj < {k_w} {{')
    lines.append(f'                            _sum = _sum + {input_var}[_ic * {in_h*in_w} + (_i + _ki) * {in_w} + (_j + _kj)] * {w_name}_v[_oc * {weight_stride} + _ic * {kernel_stride} + _ki * {k_w} + _kj];')
    lines.append(f'                            _kj = _kj + 1;')
    lines.append(f'                        }}')
    lines.append(f'                        _ki = _ki + 1;')
    lines.append(f'                    }}')
    lines.append(f'                    _ic = _ic + 1;')
    lines.append(f'                }}')
    lines.append(f'                _sum = _sum + {b_name}_v[_oc];')
    lines.append(f'                if _sum < 0.0 {{ _sum = 0.0; }}  // ReLU fused')
    lines.append(f'                {out_name}[_oc * {out_h*out_w} + _i * {out_w} + _j] = _sum;')
    lines.append(f'                _j = _j + 1;')
    lines.append(f'            }}')
    lines.append(f'            _i = _i + 1;')
    lines.append(f'        }}')
    lines.append(f'        _oc = _oc + 1;')
    lines.append(f'    }}')

def emit_fc(lines, input_var, w_name, b_name, out_name, in_features, out_features, init):
    W = init[w_name]
    B = init[b_name]
    W_flat = W.flatten()
    n_weights = len(W_flat)

    lines.append(f'    // === FC: {in_features} -> {out_features} ===')
    lines.append(f'    let {w_name}_v: [f32; {n_weights}] = [\n        {fmt_f32(W_flat)}\n    ];')
    bias_str = ', '.join('%.9g' % float(v) for v in B)
    lines.append(f'    let {b_name}_v: [f32; {out_features}] = [{bias_str}];')
    zeros = ', '.join(['0.0'] * out_features)
    lines.append(f'    let mut {out_name}: [f32; {out_features}] = [{zeros}];')

    lines.append(f'    let mut _fc_oc: int = 0;')
    lines.append(f'    while _fc_oc < {out_features} {{')
    lines.append(f'        let mut _fc_sum: f32 = 0.0;')
    lines.append(f'        let mut _fc_k: int = 0;')
    lines.append(f'        while _fc_k < {in_features} {{')
    lines.append(f'            _fc_sum = _fc_sum + {input_var}[_fc_k] * {w_name}_v[_fc_k * {out_features} + _fc_oc];')
    lines.append(f'            _fc_k = _fc_k + 1;')
    lines.append(f'        }}')
    lines.append(f'        _fc_sum = _fc_sum + {b_name}_v[_fc_oc];')
    lines.append(f'        {out_name}[_fc_oc] = _fc_sum;')
    lines.append(f'        _fc_oc = _fc_oc + 1;')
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

    # Determine input shape from graph
    model = onnx.load(model_path)
    input_info = model.graph.input[0]
    dims = [d.dim_value for d in input_info.type.tensor_type.shape.dim]
    # NCHW: [batch, in_c, in_h, in_w]
    _, in_c, in_h, in_w = dims

    lines = []
    lines.append('// Auto-generated from ' + model_path)
    lines.append(f'// Architecture: {in_c}x{in_h}x{in_w} -> Conv3x3 -> ReLU -> Flatten -> FC')
    lines.append('')
    lines.append('fn forward(inp: *f32) -> int {')

    # Walk nodes: Conv -> ReLU(fused) -> Flatten(identity) -> MatMul+Add -> Argmax
    for node in nodes:
        if node.op_type == 'Conv':
            w_name = node.input[1]
            b_name = node.input[2]
            W = init[w_name]
            out_c, _, k_h, k_w = W.shape
            emit_conv2d(lines, 'inp', w_name, b_name, 'conv_out',
                        in_c, in_h, in_w, out_c, k_h, k_w, init)
            conv_out_h = in_h - k_h + 1
            conv_out_w = in_w - k_w + 1
            flat_size = out_c * conv_out_h * conv_out_w
        elif node.op_type in ('Relu', 'Flatten'):
            pass
        elif node.op_type == 'MatMul':
            W_fc = init[node.input[1]]
            fc_in, fc_out = W_fc.shape
            # Bias from the next Add node
            fc_bias_name = None
            for n2 in nodes:
                if n2.op_type == 'Add' and n2.input[0] == node.output[0]:
                    fc_bias_name = n2.input[1]
                    break
            if fc_bias_name:
                emit_fc(lines, 'conv_out', node.input[1], fc_bias_name,
                        'logits', fc_in, fc_out, init)
                n_classes = fc_out
                break  # Done after FC

    emit_argmax(lines, 'logits', n_classes, 'ret')
    lines.append('    return ret;')
    lines.append('}')

    # Main: fixed all-0.5 input
    input_size = in_c * in_h * in_w
    lines.append('')
    lines.append('fn main() -> int {')
    input_vals = ', '.join(['0.5'] * input_size)
    lines.append(f'    let inp: [f32; {input_size}] = [{input_vals}];')
    lines.append('    return forward(&inp[0]);')
    lines.append('}')

    with open(out_path, 'w') as f:
        f.write('\n'.join(lines) + '\n')
    print(f'Generated: {out_path}')
    print(f'  Lines: {len(lines)}')
    print(f'  Input: {in_c}ch x {in_h}x{in_w} = {input_size} floats')
    print(f'  Conv out: {out_c}ch x {conv_out_h}x{conv_out_w} = {flat_size} floats (flattened)')

if __name__ == '__main__':
    model_in = sys.argv[1] if len(sys.argv) > 1 else 'examples/cnn_multi.onnx'
    model_out = sys.argv[2] if len(sys.argv) > 2 else 'examples/cnn_multi_aster.ast'
    emit_aster(model_in, model_out)