import numpy as np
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

def emit_maxpool(lines, input_var, out_name, channels, in_h, in_w, k_h, k_w, stride):
    out_h = (in_h - k_h) // stride + 1
    out_w = (in_w - k_w) // stride + 1
    out_size = channels * out_h * out_w

    lines.append(f'    // === MaxPool: {channels}ch x {in_h}x{in_w} -> {channels}ch x {out_h}x{out_w}, kernel {k_h}x{k_w}, stride {stride} ===')
    zeros = ', '.join(['0.0'] * out_size)
    lines.append(f'    let mut {out_name}: [f32; {out_size}] = [{zeros}];')

    lines.append(f'    let mut _mp_c: int = 0;')
    lines.append(f'    while _mp_c < {channels} {{')
    lines.append(f'        let mut _mp_i: int = 0;')
    lines.append(f'        while _mp_i < {out_h} {{')
    lines.append(f'            let mut _mp_j: int = 0;')
    lines.append(f'            while _mp_j < {out_w} {{')
    lines.append(f'                let mut _mp_max: f32 = -999999.0;')
    lines.append(f'                let mut _mp_ki: int = 0;')
    lines.append(f'                while _mp_ki < {k_h} {{')
    lines.append(f'                    let mut _mp_kj: int = 0;')
    lines.append(f'                    while _mp_kj < {k_w} {{')
    lines.append(f'                        let _mp_v: f32 = {input_var}[_mp_c * {in_h*in_w} + (_mp_i * {stride} + _mp_ki) * {in_w} + (_mp_j * {stride} + _mp_kj)];')
    lines.append(f'                        if _mp_v > _mp_max {{ _mp_max = _mp_v; }}')
    lines.append(f'                        _mp_kj = _mp_kj + 1;')
    lines.append(f'                    }}')
    lines.append(f'                    _mp_ki = _mp_ki + 1;')
    lines.append(f'                }}')
    lines.append(f'                {out_name}[_mp_c * {out_h*out_w} + _mp_i * {out_w} + _mp_j] = _mp_max;')
    lines.append(f'                _mp_j = _mp_j + 1;')
    lines.append(f'            }}')
    lines.append(f'            _mp_i = _mp_i + 1;')
    lines.append(f'        }}')
    lines.append(f'        _mp_c = _mp_c + 1;')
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
    # Track current tensor through pipeline
    cur_var = 'inp'
    cur_c = in_c
    cur_h = in_h
    cur_w = in_w
    n_classes = None

    for node in nodes:
        if node.op_type == 'Conv':
            w_name = node.input[1]
            b_name = node.input[2]
            W = init[w_name]
            out_c, _, k_h, k_w = W.shape
            emit_conv2d(lines, cur_var, w_name, b_name, 'conv_out',
                        cur_c, cur_h, cur_w, out_c, k_h, k_w, init)
            cur_var = 'conv_out'
            cur_c = out_c
            cur_h = cur_h - k_h + 1
            cur_w = cur_w - k_w + 1
        elif node.op_type in ('Relu', 'Flatten'):
            pass  # ReLU fused into conv; Flatten = identity on 1D
        elif node.op_type == 'MaxPool':
            k = [int(d) for d in node.attribute[0].ints] if len(node.attribute) > 0 and node.attribute[0].name == 'kernel_shape' else [2, 2]
            s = [int(d) for d in node.attribute[1].ints] if len(node.attribute) > 1 and node.attribute[1].name == 'strides' else [2, 2]
            k_h, k_w = k[0], k[1]
            stride = s[0]
            emit_maxpool(lines, cur_var, 'pool_out', cur_c, cur_h, cur_w, k_h, k_w, stride)
            cur_var = 'pool_out'
            cur_h = (cur_h - k_h) // stride + 1
            cur_w = (cur_w - k_w) // stride + 1
        elif node.op_type == 'MatMul':
            W_fc = init[node.input[1]]
            fc_in, fc_out = W_fc.shape
            fc_bias_name = None
            for n2 in nodes:
                if n2.op_type == 'Add' and n2.input[0] == node.output[0]:
                    fc_bias_name = n2.input[1]
                    break
            if fc_bias_name:
                emit_fc(lines, cur_var, node.input[1], fc_bias_name,
                        'logits', fc_in, fc_out, init)
                n_classes = fc_out
                break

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
    print(f'  Final: {cur_c}ch x {cur_h}x{cur_w}')

if __name__ == '__main__':
    model_in = sys.argv[1] if len(sys.argv) > 1 else 'examples/cnn_multi.onnx'
    model_out = sys.argv[2] if len(sys.argv) > 2 else 'examples/cnn_multi_aster.ast'
    emit_aster(model_in, model_out)

# ============================================================
# INT8 quantization helpers
# ============================================================

def quantize_int8(arr_f32):
    import numpy as np
    a = np.array(arr_f32, dtype=np.float32)
    max_abs = float(np.abs(a).max()) if a.size else 0.0
    if max_abs < 1e-8:
        return np.zeros_like(a, dtype=np.int8), 1.0
    scale = 127.0 / max_abs
    w_int8 = np.clip(np.round(a * scale), -127, 127).astype(np.int8)
    return w_int8, scale

def fmt_int8_char(arr_int8):
    parts = []
    for v in arr_int8.flatten():
        v = int(v)
        if v < 0:
            parts.append('(0 - %d) as char' % (-v))
        else:
            parts.append('%d as char' % v)
    return ', '.join(parts)

def emit_conv2d_int8(lines, w_name, b_name, out_name, in_c, in_h, in_w, out_c, k_h, k_w, init, fixed_input):
    import numpy as np
    W_f32 = np.array(init[w_name])
    B_f32 = init[b_name]
    W_i8, scale_w = quantize_int8(W_f32)
    X_i8, scale_x = quantize_int8(np.array(fixed_input))
    scale_total = scale_w * scale_x
    out_h = in_h - k_h + 1
    out_w = in_w - k_w + 1
    out_size = out_c * out_h * out_w
    n_weights = W_i8.size
    n_inputs = X_i8.size
    in_hw = in_h * in_w
    k_hw = k_h * k_w
    out_hw = out_h * out_w
    weight_stride = in_c * k_hw

    lines.append('    // INT8 Conv: %dx%dx%d -> %dx%dx%d (scale=%.3f)' % (in_c, in_h, in_w, out_c, out_h, out_w, scale_total))
    lines.append('    let W_q: [char; %d] = [%s];' % (n_weights, fmt_int8_char(W_i8)))
    lines.append('    let X_q: [char; %d] = [%s];' % (n_inputs, fmt_int8_char(X_i8)))
    lines.append('    let scale: f32 = %.9g;' % scale_total)
    bias_str = ', '.join('%.9g' % float(v) for v in B_f32)
    lines.append('    let B: [f32; %d] = [%s];' % (out_c, bias_str))
    zeros = ', '.join(['0.0'] * out_size)
    lines.append('    let mut %s: [f32; %d] = [%s];' % (out_name, out_size, zeros))

    lines.append('    let mut _oc: int = 0;')
    lines.append('    while _oc < %d {' % out_c)
    lines.append('        let mut _i: int = 0;')
    lines.append('        while _i < %d {' % out_h)
    lines.append('            let mut _j: int = 0;')
    lines.append('            while _j < %d {' % out_w)
    lines.append('                let mut _sum_i: int = 0;')
    lines.append('                let mut _ic: int = 0;')
    lines.append('                while _ic < %d {' % in_c)
    lines.append('                    let mut _ki: int = 0;')
    lines.append('                    while _ki < %d {' % k_h)
    lines.append('                        let mut _kj: int = 0;')
    lines.append('                        while _kj < %d {' % k_w)
    lines.append('                            _sum_i = _sum_i + (X_q[_ic * %d + (_i + _ki) * %d + (_j + _kj)] as int) * (W_q[_oc * %d + _ic * %d + _ki * %d + _kj] as int);' % (in_hw, in_w, weight_stride, k_hw, k_w))
    lines.append('                            _kj = _kj + 1;')
    lines.append('                        }')
    lines.append('                        _ki = _ki + 1;')
    lines.append('                    }')
    lines.append('                    _ic = _ic + 1;')
    lines.append('                }')
    lines.append('                let _sum_f: f32 = (_sum_i as f32) / scale + B[_oc];')
    lines.append('                if _sum_f < 0.0 {')
    lines.append('                    %s[_oc * %d + _i * %d + _j] = 0.0;' % (out_name, out_hw, out_w))
    lines.append('                } else {')
    lines.append('                    %s[_oc * %d + _i * %d + _j] = _sum_f;' % (out_name, out_hw, out_w))
    lines.append('                }')
    lines.append('                _j = _j + 1;')
    lines.append('            }')
    lines.append('            _i = _i + 1;')
    lines.append('        }')
    lines.append('        _oc = _oc + 1;')
    lines.append('    }')

def emit_aster_int8(model_path, out_path):
    import numpy as np
    init, nodes = load_weights(model_path)
    model = onnx.load(model_path)
    input_info = model.graph.input[0]
    dims = [d.dim_value for d in input_info.type.tensor_type.shape.dim]
    _, in_c, in_h, in_w = dims
    input_size = in_c * in_h * in_w
    fixed_input = np.full(input_size, 0.5, dtype=np.float32)

    lines = []
    lines.append('// INT8 quantized CNN from %s' % model_path)
    lines.append('fn forward() -> int {')

    cur_c = in_c
    cur_h = in_h
    cur_w = in_w
    cur_var = None
    n_classes = None

    for node in nodes:
        if node.op_type == 'Conv':
            w_name = node.input[1]
            b_name = node.input[2]
            W = init[w_name]
            out_c, _, k_h, k_w = W.shape
            emit_conv2d_int8(lines, w_name, b_name, 'conv_out',
                             cur_c, cur_h, cur_w, out_c, k_h, k_w, init, fixed_input)
            cur_var = 'conv_out'
            cur_c = out_c
            cur_h = cur_h - k_h + 1
            cur_w = cur_w - k_w + 1
        elif node.op_type in ('Relu', 'Flatten'):
            pass
        elif node.op_type == 'MaxPool':
            k_h, k_w, stride = 2, 2, 2
            for attr in node.attribute:
                if attr.name == 'kernel_shape' and len(attr.ints) >= 2:
                    k_h, k_w = int(attr.ints[0]), int(attr.ints[1])
                elif attr.name == 'strides' and len(attr.ints) >= 1:
                    stride = int(attr.ints[0])
            emit_maxpool(lines, cur_var, 'pool_out', cur_c, cur_h, cur_w, k_h, k_w, stride)
            cur_var = 'pool_out'
            cur_h = (cur_h - k_h) // stride + 1
            cur_w = (cur_w - k_w) // stride + 1
        elif node.op_type == 'MatMul':
            W_fc = init[node.input[1]]
            fc_in, fc_out = W_fc.shape
            fc_bias = None
            for n2 in nodes:
                if n2.op_type == 'Add' and n2.input[0] == node.output[0]:
                    fc_bias = n2.input[1]
                    break
            if fc_bias:
                emit_fc(lines, cur_var, node.input[1], fc_bias, 'logits', fc_in, fc_out, init)
                n_classes = fc_out
                break

    emit_argmax(lines, 'logits', n_classes, 'ret')
    lines.append('    return ret;')
    lines.append('}')
    lines.append('')
    lines.append('fn main() -> int {')
    lines.append('    return forward();')
    lines.append('}')

    with open(out_path, 'w', encoding='utf-8') as f:
        f.write('\n'.join(lines) + '\n')
    print('Generated: %s' % out_path)
    print('  Lines: %d' % len(lines))
