"""Standalone pure-int8 CNN transpiler — no f32 in generated code."""
import numpy as np
import onnx
from onnx import numpy_helper
import sys

def load_weights(model_path):
    model = onnx.load(model_path)
    init = {i.name: numpy_helper.to_array(i) for i in model.graph.initializer}
    return init, list(model.graph.node), model

def quantize_int8(arr_f32):
    a = np.array(arr_f32, dtype=np.float32)
    max_abs = float(np.abs(a).max()) if a.size else 0.0
    if max_abs < 1e-8:
        return np.zeros_like(a, dtype=np.int8), 1.0
    scale = 127.0 / max_abs
    return np.clip(np.round(a * scale), -127, 127).astype(np.int8), scale

def fmt_int8_char(arr):
    parts = []
    for v in arr.flatten():
        v = int(v)
        parts.append('(0 - %d) as char' % (-v) if v < 0 else '%d as char' % v)
    return ', '.join(parts)

def emit_pure_int8(model_path, out_path):
    init, nodes, model = load_weights(model_path)
    dims = [d.dim_value for d in model.graph.input[0].type.tensor_type.shape.dim]
    _, in_c, in_h, in_w = dims
    input_size = in_c * in_h * in_w
    fixed_input = np.full(input_size, 0.5, dtype=np.float32)

    lines = ['// Pure-int8 CNN from %s' % model_path, 'fn forward() -> int {']
    cur_var = None
    cur_scale = 1.0
    cur_shape = (in_c, in_h, in_w)
    n_classes = 0

    for node in nodes:
        if node.op_type == 'Conv':
            W = np.array(init[node.input[1]])
            B = np.array(init[node.input[2]])
            out_c, _, k_h, k_w = W.shape
            W_i8, sw = quantize_int8(W)

            if cur_var is None:
                X_i8, sx = quantize_int8(fixed_input)
                ls = sw * sx
                x_var = 'X_q'
                lines.append('    let X_q: [char; %d] = [%s];' % (X_i8.size, fmt_int8_char(X_i8)))
                ihw, iwp = in_h * in_w, in_w
            else:
                ls = cur_scale * sw
                x_var = cur_var
                ihw, iwp = cur_shape[1] * cur_shape[2], cur_shape[2]

            oh = cur_shape[1] - k_h + 1
            ow = cur_shape[2] - k_w + 1
            osz = out_c * oh * ow
            B_int = np.round(B * ls).astype(np.int64)
            bstr = ', '.join(str(int(v)) for v in B_int)
            zeros = ', '.join(['0'] * osz)

            lines.append('    let W_q: [char; %d] = [%s];' % (W_i8.size, fmt_int8_char(W_i8)))
            lines.append('    let B_q: [int; %d] = [%s];' % (out_c, bstr))
            lines.append('    let mut conv_out: [int; %d] = [%s];' % (osz, zeros))

            ws = in_c * k_h * k_w
            ks = k_h * k_w
            ohw = oh * ow

            for pre in ['    let mut _oc: int = 0;', '    while _oc < %d {' % out_c,
                        '        let mut _i: int = 0;', '        while _i < %d {' % oh,
                        '            let mut _j: int = 0;', '            while _j < %d {' % ow,
                        '                let mut _sum: int = 0;',
                        '                let mut _ic: int = 0;', '                while _ic < %d {' % in_c,
                        '                    let mut _ki: int = 0;', '                    while _ki < %d {' % k_h,
                        '                        let mut _kj: int = 0;', '                        while _kj < %d {' % k_w]:
                lines.append(pre)
            lines.append('                            _sum = _sum + (%s[_ic * %d + (_i + _ki) * %d + (_j + _kj)] as int) * (W_q[_oc * %d + _ic * %d + _ki * %d + _kj] as int);' % (x_var, ihw, iwp, ws, ks, k_w))
            for post in ['                            _kj = _kj + 1;', '                        }',
                         '                        _ki = _ki + 1;', '                    }',
                         '                    _ic = _ic + 1;', '                }',
                         '                _sum = _sum + B_q[_oc];',
                         '                if _sum < 0 { _sum = 0; }',
                         '                conv_out[_oc * %d + _i * %d + _j] = _sum;' % (ohw, ow),
                         '                _j = _j + 1;', '            }',
                         '            _i = _i + 1;', '        }',
                         '        _oc = _oc + 1;', '    }']:
                lines.append(post)

            cur_var = 'conv_out'
            cur_scale = ls
            cur_shape = (out_c, oh, ow)

        elif node.op_type == 'MaxPool':
            k_h, k_w, stride = 2, 2, 2
            for attr in node.attribute:
                if attr.name == 'kernel_shape' and len(attr.ints) >= 2:
                    k_h, k_w = int(attr.ints[0]), int(attr.ints[1])
                elif attr.name == 'strides' and len(attr.ints) >= 1:
                    stride = int(attr.ints[0])
            oh = (cur_shape[1] - k_h) // stride + 1
            ow = (cur_shape[2] - k_w) // stride + 1
            osz = cur_shape[0] * oh * ow
            ihw = cur_shape[1] * cur_shape[2]
            ohw = oh * ow
            zeros = ', '.join(['0'] * osz)

            lines.append('    let mut pool_out: [int; %d] = [%s];' % (osz, zeros))
            for pre in ['    let mut _mp_c: int = 0;', '    while _mp_c < %d {' % cur_shape[0],
                        '        let mut _mp_i: int = 0;', '        while _mp_i < %d {' % oh,
                        '            let mut _mp_j: int = 0;', '            while _mp_j < %d {' % ow,
                        '                let mut _mp_max: int = %s[_mp_c * %d + (_mp_i * %d) * %d + _mp_j * %d];' % (cur_var, ihw, stride, cur_shape[2], stride),
                        '                let mut _mp_ki: int = 0;', '                while _mp_ki < %d {' % k_h,
                        '                    let mut _mp_kj: int = 0;', '                    while _mp_kj < %d {' % k_w]:
                lines.append(pre)
            lines.append('                        let _mp_v: int = %s[_mp_c * %d + (_mp_i * %d + _mp_ki) * %d + (_mp_j * %d + _mp_kj)];' % (cur_var, ihw, stride, cur_shape[2], stride))
            for post in ['                        if _mp_v > _mp_max { _mp_max = _mp_v; }',
                         '                        _mp_kj = _mp_kj + 1;', '                    }',
                         '                    _mp_ki = _mp_ki + 1;', '                }',
                         '                pool_out[_mp_c * %d + _mp_i * %d + _mp_j] = _mp_max;' % (ohw, ow),
                         '                _mp_j = _mp_j + 1;', '            }',
                         '            _mp_i = _mp_i + 1;', '        }',
                         '        _mp_c = _mp_c + 1;', '    }']:
                lines.append(post)

            cur_var = 'pool_out'
            cur_shape = (cur_shape[0], oh, ow)

        elif node.op_type == 'MatMul':
            W_fc = np.array(init[node.input[1]])
            fc_in, fc_out = W_fc.shape
            fc_bias_name = None
            for n2 in nodes:
                if n2.op_type == 'Add' and n2.input[0] == node.output[0]:
                    fc_bias_name = n2.input[1]
                    break
            if fc_bias_name:
                B_fc = np.array(init[fc_bias_name])
                W_fc_i8, sw = quantize_int8(W_fc)
                ls = cur_scale * sw
                B_int = np.round(B_fc * ls).astype(np.int64)
                bstr = ', '.join(str(int(v)) for v in B_int)
                zeros = ', '.join(['0'] * fc_out)

                lines.append('    let W_fc_q: [char; %d] = [%s];' % (W_fc_i8.size, fmt_int8_char(W_fc_i8)))
                lines.append('    let B_fc_q: [int; %d] = [%s];' % (fc_out, bstr))
                lines.append('    let mut logits: [int; %d] = [%s];' % (fc_out, zeros))
                for pre in ['    let mut _fc_oc: int = 0;', '    while _fc_oc < %d {' % fc_out,
                            '        let mut _fc_sum: int = 0;',
                            '        let mut _fc_k: int = 0;', '        while _fc_k < %d {' % fc_in]:
                    lines.append(pre)
                lines.append('            _fc_sum = _fc_sum + (%s[_fc_k] as int) * (W_fc_q[_fc_k * %d + _fc_oc] as int);' % (cur_var, fc_out))
                for post in ['            _fc_k = _fc_k + 1;', '        }',
                             '        _fc_sum = _fc_sum + B_fc_q[_fc_oc];',
                             '        logits[_fc_oc] = _fc_sum;',
                             '        _fc_oc = _fc_oc + 1;', '    }']:
                    lines.append(post)

                n_classes = fc_out
                cur_var = 'logits'
                break

    lines.append('    let mut ret: int = 0;')
    lines.append('    let mut _best: int = logits[0];')
    lines.append('    let mut _idx: int = 1;')
    lines.append('    while _idx < %d {' % n_classes)
    lines.append('        if logits[_idx] > _best {')
    lines.append('            _best = logits[_idx];')
    lines.append('            ret = _idx;')
    lines.append('        }')
    lines.append('        _idx = _idx + 1;')
    lines.append('    }')
    lines.append('    return ret;')
    lines.append('}')
    lines.append('fn main() -> int { return forward(); }')

    with open(out_path, 'w') as f:
        f.write('\n'.join(lines) + '\n')
    print('Generated: %s (%d lines)' % (out_path, len(lines)))

if __name__ == '__main__':
    model = sys.argv[1] if len(sys.argv) > 1 else 'examples/cnn_maxpool.onnx'
    out = sys.argv[2] if len(sys.argv) > 2 else 'examples/cnn_maxpool_int8_pure.ast'
    emit_pure_int8(model, out)