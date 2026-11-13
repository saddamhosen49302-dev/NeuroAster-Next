#!/usr/bin/env python3
"""
onnx2verilog.py - ONNX to synthesizable Verilog transpiler.

Pipeline:  ONNX model -> Verilog HDL -> FPGA/ASIC

Supported:
  Phase 1: MatMul (FC), Add, ReLU, Sigmoid, Tanh, Identity
  Phase 2: Conv2d 1->1 channel, MaxPool 1-channel, Flatten
  Phase 3: Conv2d multi-channel (Cin,Cout>1), MaxPool multi-channel

Fixed-point Q-format with configurable width/fractional bits.
Auto-generated testbench with reference comparison.

NOTE: Output uses SystemVerilog unpacked array ports (input x [0:N-1]).
      Validate with `iverilog -g2012` or vendor tools (Vivado, Quartus).

Usage:
  python tools/onnx2verilog.py examples/xor.onnx -o xor_nn.v
  python tools/onnx2verilog.py examples/cnn_small.onnx -o cnn_small.v
  python tools/onnx2verilog.py examples/cnn_maxpool.onnx -o cnn_mp.v
"""
import argparse
import numpy as np
import onnx
from onnx import numpy_helper


def vlit(val, bits):
    val = int(val)
    if val < 0:
        return f"-{bits}'sd{-val}"
    return f"{bits}'sd{val}"


def quantize(arr, bits, frac):
    arr = np.asarray(arr, dtype=np.float64)
    max_val = (1 << (bits - 1)) - 1
    min_val = -(1 << (bits - 1))
    q = np.round(arr * (1 << frac)).astype(np.int64)
    return np.clip(q, min_val, max_val)


def extract_layers(model):
    init_dict = {i.name: numpy_helper.to_array(i) for i in model.graph.initializer}
    layers, cur_w = [], None
    for node in model.graph.node:
        if node.op_type == "Conv":
            W = init_dict[node.input[1]]
            b = init_dict[node.input[2]] if len(node.input) > 2 and node.input[2] else np.zeros(W.shape[0])
            attrs = {}
            for a in node.attribute:
                if a.type == onnx.AttributeProto.INTS:
                    attrs[a.name] = list(a.ints)
                elif a.type == onnx.AttributeProto.INT:
                    attrs[a.name] = a.i
            layers.append({
                "type": "Conv", "W": W, "b": b, "act": None,
                "strides": attrs.get("strides", [1, 1]),
                "pads": attrs.get("pads", [0, 0, 0, 0]),
                "group": attrs.get("group", 1),
            })
        elif node.op_type == "MaxPool":
            attrs = {}
            for a in node.attribute:
                if a.type == onnx.AttributeProto.INTS:
                    attrs[a.name] = list(a.ints)
                elif a.type == onnx.AttributeProto.INT:
                    attrs[a.name] = a.i
            layers.append({
                "type": "MaxPool",
                "kernel": attrs.get("kernel_shape", [2, 2]),
                "strides": attrs.get("strides", attrs.get("kernel_shape", [2, 2])),
                "pads": attrs.get("pads", [0, 0, 0, 0]),
            })
        elif node.op_type == "Flatten":
            layers.append({"type": "Flatten"})
        elif node.op_type == "MatMul":
            cur_w = init_dict[node.input[1]]
        elif node.op_type == "Add" and cur_w is not None:
            layers.append({"type": "FC", "W": cur_w, "b": init_dict[node.input[1]], "act": None})
            cur_w = None
        elif node.op_type in ("Relu", "Sigmoid", "Tanh", "Identity"):
            if layers and layers[-1].get("act") is None and layers[-1]["type"] in ("Conv", "FC"):
                layers[-1]["act"] = node.op_type
    for layer in layers:
        if layer.get("act") is None and layer["type"] in ("Conv", "FC"):
            layer["act"] = "Identity"
    return layers


def emit_activation(lines, src, dst, act, bits, frac):
    two, one, half = 2 << frac, 1 << frac, 1 << (frac - 1)
    if act == "Relu":
        lines.append(f"    assign {dst} = ({src} > 0) ? {src} : {vlit(0, bits)};")
    elif act == "Sigmoid":
        lines.append(f"    assign {dst} = ({src} >= {vlit(two, bits)}) ? {vlit(one, bits)} :")
        lines.append(f"                    ({src} <= {vlit(-two, bits)}) ? {vlit(0, bits)} :")
        lines.append(f"                    {vlit(half, bits)} + ({src} >>> 2);")
    elif act == "Tanh":
        lines.append(f"    assign {dst} = ({src} >= {vlit(two, bits)}) ? {vlit(one, bits)} :")
        lines.append(f"                    ({src} <= {vlit(-two, bits)}) ? {vlit(-one, bits)} :")
        lines.append(f"                    ({src} >>> 1);")
    else:
        lines.append(f"    assign {dst} = {src};")


def emit_adder_tree(lines, leaves, prefix, bits):
    if len(leaves) == 0:
        return vlit(0, bits)
    if len(leaves) == 1:
        return leaves[0]
    level = 0
    cur = list(leaves)
    while len(cur) > 1:
        nxt = []
        for i in range(0, len(cur), 2):
            if i + 1 < len(cur):
                name = f"{prefix}_t{level}_{i//2}"
                lines.append(f"    wire signed [{bits-1}:0] {name};")
                lines.append(f"    assign {name} = {cur[i]} + {cur[i+1]};")
                nxt.append(name)
            else:
                nxt.append(cur[i])
        cur = nxt
        level += 1
    return cur[0]


def emit_conv_layer(lines, in_name, C, H, W, layer, prefix, bits, frac):
    Wt = layer["W"]
    b = layer["b"]
    Cout, Cin, KH, KW = Wt.shape  # ONNX Conv weight: (Cout, Cin, KH, KW)
    stride_h, stride_w = layer["strides"]
    pad_t, pad_l, pad_b, pad_r = layer["pads"]
    if layer["group"] != 1:
        raise NotImplementedError(f"grouped conv not supported (group={layer['group']})")
    if pad_t != 0 or pad_b != 0 or pad_l != 0 or pad_r != 0:
        raise NotImplementedError(f"padding not supported (pads={layer['pads']})")

    OH = (H - KH) // stride_h + 1
    OW = (W - KW) // stride_w + 1
    n_out = Cout * OH * OW

    Wq = quantize(Wt, bits, frac)  # (Cout, Cin, KH, KW)
    bq = quantize(b, bits, frac)    # (Cout,)

    lines.append(f"    // === Conv2d: in({C},{H},{W}) -> out({Cout},{OH},{OW}), k{KH}x{KW}, stride {stride_h}x{stride_w} ===")
    lines.append(f"    wire signed [{bits-1}:0] {prefix}_pre [0:{n_out-1}];")
    lines.append(f"    wire signed [{bits-1}:0] {prefix} [0:{n_out-1}];")

    for oc in range(Cout):
        for oy in range(OH):
            for ox in range(OW):
                o_idx = oc * (OH * OW) + oy * OW + ox
                products = []
                for ic in range(Cin):
                    for ky in range(KH):
                        for kx in range(KW):
                            ki = ((ic * KH) + ky) * KW + kx
                            iy = oy * stride_h + ky
                            ix = ox * stride_w + kx
                            inp_idx = ic * (H * W) + iy * W + ix
                            w = int(Wq[oc, ic, ky, kx])
                            if w == 0:
                                continue
                            pf = f"{prefix}_p{oc}_{oy}_{ox}_{ki}_full"
                            ps = f"{prefix}_p{oc}_{oy}_{ox}_{ki}"
                            lines.append(f"    wire signed [{2*bits-1}:0] {pf};")
                            lines.append(f"    assign {pf} = {vlit(w, bits)} * {in_name}[{inp_idx}];")
                            lines.append(f"    wire signed [{bits-1}:0] {ps};")
                            lines.append(f"    assign {ps} = {pf} >>> {frac};")
                            products.append(ps)

                leaves = [vlit(int(bq[oc]), bits)] + products
                root = emit_adder_tree(lines, leaves, f"{prefix}_a{oc}_{oy}_{ox}", bits)
                lines.append(f"    assign {prefix}_pre[{o_idx}] = {root};")
                emit_activation(lines, f"{prefix}_pre[{o_idx}]", f"{prefix}[{o_idx}]", layer["act"], bits, frac)
        lines.append("")

    return Cout, OH, OW, n_out


def emit_maxpool(lines, in_name, C, H, W, layer, prefix, bits):
    KH, KW = layer["kernel"]
    SH, SW = layer["strides"]
    pad_t, pad_l, pad_b, pad_r = layer["pads"]
    if pad_t or pad_b or pad_l or pad_r:
        raise NotImplementedError(f"MaxPool padding not supported (pads={layer['pads']})")
    OH = (H - KH) // SH + 1
    OW = (W - KW) // SW + 1
    n_out = C * OH * OW
    lines.append(f"    // === MaxPool {KH}x{KW}/{SH}x{SW}: in({C},{H},{W}) -> out({C},{OH},{OW}) ===")
    lines.append(f"    wire signed [{bits-1}:0] {prefix} [0:{n_out-1}];")
    for c in range(C):
        for oy in range(OH):
            for ox in range(OW):
                o_idx = c * (OH * OW) + oy * OW + ox
                vals = []
                for ky in range(KH):
                    for kx in range(KW):
                        iy = oy * SH + ky
                        ix = ox * SW + kx
                        inp_idx = c * (H * W) + iy * W + ix
                        vals.append(f"{in_name}[{inp_idx}]")
                expr = vals[0]
                for v in vals[1:]:
                    expr = f"(({expr}) > ({v}) ? ({expr}) : ({v}))"
                lines.append(f"    assign {prefix}[{o_idx}] = {expr};")
        lines.append("")
    return C, OH, OW, n_out


def emit_fc(lines, in_name, n_in, layer, prefix, bits, frac):
    Wq = quantize(layer["W"], bits, frac)
    bq = quantize(layer["b"], bits, frac)
    n_out = Wq.shape[1]
    lines.append(f"    // === FC: {n_in} -> {n_out} ===")
    lines.append(f"    wire signed [{bits-1}:0] {prefix}_pre [0:{n_out-1}];")
    lines.append(f"    wire signed [{bits-1}:0] {prefix} [0:{n_out-1}];")
    for j in range(n_out):
        products = []
        for i in range(n_in):
            w = int(Wq[i, j])
            if w == 0:
                continue
            pf = f"{prefix}_p{i}_{j}_full"
            ps = f"{prefix}_p{i}_{j}"
            lines.append(f"    wire signed [{2*bits-1}:0] {pf};")
            lines.append(f"    assign {pf} = {vlit(w, bits)} * {in_name}[{i}];")
            lines.append(f"    wire signed [{bits-1}:0] {ps};")
            lines.append(f"    assign {ps} = {pf} >>> {frac};")
            products.append(ps)

        leaves = [vlit(int(bq[j]), bits)] + products
        root = emit_adder_tree(lines, leaves, f"{prefix}_a{j}", bits)
        lines.append(f"    assign {prefix}_pre[{j}] = {root};")
        emit_activation(lines, f"{prefix}_pre[{j}]", f"{prefix}[{j}]", layer["act"], bits, frac)
        lines.append("")
    return n_out


def infer_shapes(model, layers):
    inp = model.graph.input[0]
    dims = [d.dim_value for d in inp.type.tensor_type.shape.dim]
    # Normalize to (C, H, W)
    if len(dims) == 4:
        c, h, w = dims[1], dims[2], dims[3]
    elif len(dims) == 3:
        c, h, w = dims[0], dims[1], dims[2]
    elif len(dims) == 2:
        c, h, w = 1, 1, dims[1]
    else:
        c, h, w = 1, 1, dims[0]
    cur = (c, h, w)

    shapes = [cur]
    for layer in layers:
        t = layer["type"]
        if t == "Conv":
            Wt = layer["W"]
            cout, cin, kh, kw = Wt.shape  # ONNX Conv weight: (Cout, Cin, KH, KW)
            sh, sw = layer["strides"]
            pt, pl, pb, pr = layer["pads"]
            cin, H, W = cur
            oh = (H + pt + pb - kh) // sh + 1
            ow = (W + pl + pr - kw) // sw + 1
            cur = (cout, oh, ow)
        elif t == "MaxPool":
            kh, kw = layer["kernel"]
            sh, sw = layer["strides"]
            pt, pl, pb, pr = layer["pads"]
            C, H, W = cur
            oh = (H + pt + pb - kh) // sh + 1
            ow = (W + pl + pr - kw) // sw + 1
            cur = (C, oh, ow)
        elif t == "Flatten":
            C, H, W = cur
            cur = (1, 1, C * H * W)
        elif t == "FC":
            nin = layer["W"].shape[0]
            nout = layer["W"].shape[1]
            cur = (1, 1, nout)
        shapes.append(cur)
    return shapes


def emit_module(model, layers, bits, frac, module_name):
    shapes = infer_shapes(model, layers)
    c0, h0, w0 = shapes[0]
    n_input = c0 * h0 * w0
    cN, hN, wN = shapes[-1]
    n_output = cN * hN * wN

    lines = [
        f"// Auto-generated by onnx2verilog.py",
        f"// Q{bits-frac}.{frac} fixed-point, {len(layers)} layer(s)",
        ""
    ]
    lines.append(f"module {module_name} (")
    ports = [f"    input  wire signed [{bits-1}:0] x [0:{n_input-1}]"]
    ports.append(f"    output wire signed [{bits-1}:0] y [0:{n_output-1}]")
    lines.append(",\n".join(ports))
    lines.append(");")
    lines.append("")

    cur_name = "x"
    last_name = None
    for li, layer in enumerate(layers):
        t = layer["type"]
        prefix = f"l{li}"
        cur_shape = shapes[li]
        if t == "Conv":
            C, H, W = cur_shape
            _, _, _, n = emit_conv_layer(lines, cur_name, C, H, W, layer, prefix, bits, frac)
            cur_name = prefix
        elif t == "MaxPool":
            C, H, W = cur_shape
            _, _, _, n = emit_maxpool(lines, cur_name, C, H, W, layer, prefix, bits)
            cur_name = prefix
        elif t == "Flatten":
            lines.append(f"    // === Flatten (identity, shape preserved on wire) ===")
        elif t == "FC":
            n_in_flat = cur_shape[0] * cur_shape[1] * cur_shape[2]
            n = emit_fc(lines, cur_name, n_in_flat, layer, prefix, bits, frac)
            cur_name = prefix
        last_name = cur_name

    lines.append("    // === Output tie-off ===")
    for j in range(n_output):
        lines.append(f"    assign y[{j}] = {last_name}[{j}];")
    lines.append("")
    lines.append("endmodule")
    return "\n".join(lines) + "\n", n_input, n_output


# ─── Reference (Python) implementations ─────────────────────────────
def ref_conv(in_q, C, H, W, layer, bits, frac):
    Wt = layer["W"]
    Cout, Cin, KH, KW = Wt.shape  # ONNX Conv weight: (Cout, Cin, KH, KW)
    sh, sw = layer["strides"]
    OH = (H - KH) // sh + 1
    OW = (W - KW) // sw + 1
    Wq = quantize(Wt, bits, frac)
    bq = quantize(layer["b"], bits, frac)
    act = layer["act"]
    out = []
    for oc in range(Cout):
        for oy in range(OH):
            for ox in range(OW):
                acc = int(bq[oc])
                for ic in range(C):
                    for ky in range(KH):
                        for kx in range(KW):
                            iy = oy * sh + ky
                            ix = ox * sw + kx
                            inp = in_q[ic * (H * W) + iy * W + ix]
                            acc += (int(Wq[oc, ic, ky, kx]) * inp) >> frac
                if act == "Relu":
                    acc = max(0, acc)
                out.append(acc)
    return out


def ref_maxpool(in_q, C, H, W, layer):
    KH, KW = layer["kernel"]
    SH, SW = layer["strides"]
    OH = (H - KH) // SH + 1
    OW = (W - KW) // SW + 1
    out = []
    for c in range(C):
        for oy in range(OH):
            for ox in range(OW):
                vals = []
                for ky in range(KH):
                    for kx in range(KW):
                        iy = oy * SH + ky
                        ix = ox * SW + kx
                        vals.append(in_q[c * (H * W) + iy * W + ix])
                out.append(max(vals))
    return out


def ref_fc(in_q, layer, bits, frac):
    Wq = quantize(layer["W"], bits, frac)
    bq = quantize(layer["b"], bits, frac)
    act = layer["act"]
    out = []
    for j in range(Wq.shape[1]):
        acc = int(bq[j])
        for i in range(Wq.shape[0]):
            acc += (int(Wq[i, j]) * in_q[i]) >> frac
        if act == "Relu":
            acc = max(0, acc)
        elif act == "Sigmoid":
            two, one, half = 2 << frac, 1 << frac, 1 << (frac - 1)
            acc = one if acc >= two else (0 if acc <= -two else half + (acc >> 2))
        elif act == "Tanh":
            two, one = 2 << frac, 1 << frac
            acc = one if acc >= two else (-one if acc <= -two else acc >> 1)
        out.append(acc)
    return out


def ref_forward(layers, shapes, in_q, bits, frac):
    cur = in_q
    for li, layer in enumerate(layers):
        t = layer["type"]
        C, H, W = shapes[li]
        if t == "Conv":
            cur = ref_conv(cur, C, H, W, layer, bits, frac)
        elif t == "MaxPool":
            cur = ref_maxpool(cur, C, H, W, layer)
        elif t == "Flatten":
            pass
        elif t == "FC":
            cur = ref_fc(cur, layer, bits, frac)
    return cur


def emit_tb(module_name, n_in, n_out, bits, frac, vectors):
    L = ["`timescale 1ns/1ps", f"module tb_{module_name};", ""]
    L.append(f"    reg signed [{bits-1}:0] x [0:{n_in-1}];")
    L.append(f"    wire signed [{bits-1}:0] y [0:{n_out-1}];")
    L.append("")
    L.append(f"    {module_name} DUT (.x(x), .y(y));")
    L.append("")
    L.append("    integer errors;")
    L.append("    initial begin")
    L.append("        errors = 0;")
    L.append(f"        $display(\"== {module_name} :: {len(vectors)} vectors ==\");")
    L.append("")
    for ti, (inp, exp) in enumerate(vectors):
        L.append(f"        // vector {ti+1}")
        for i, v in enumerate(inp):
            L.append(f"        x[{i}] = {vlit(v, bits)};")
        L.append("        #10;")
        for j, v in enumerate(exp):
            L.append(f"        if (y[{j}] !== {vlit(v, bits)}) begin")
            L.append(f"            $display(\"  FAIL[{ti+1}] y[{j}]: exp=%0d got=%0d\", {vlit(v, bits)}, y[{j}]);")
            L.append(f"            errors = errors + 1;")
            L.append(f"        end")
        L.append("")
    L.append("        if (errors == 0) $display(\"PASS\");")
    L.append("        else $display(\"FAIL: %0d errors\", errors);")
    L.append("        $finish;")
    L.append("    end")
    L.append("endmodule")
    return "\n".join(L) + "\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("input")
    ap.add_argument("-o", "--output", required=True)
    ap.add_argument("--bits", type=int, default=16)
    ap.add_argument("--frac", type=int, default=8)
    ap.add_argument("--module", default="nn_top")
    ap.add_argument("--no-tb", action="store_true")
    args = ap.parse_args()

    print(f"Loading {args.input}...")
    model = onnx.load(args.input)
    layers = extract_layers(model)
    print(f"  {len(layers)} layer(s):")
    for i, l in enumerate(layers):
        t = l["type"]
        if t in ("Conv", "FC"):
            print(f"    L{i}: {t} W{l['W'].shape} act={l['act']}")
        elif t == "MaxPool":
            print(f"    L{i}: MaxPool k={l['kernel']} stride={l['strides']}")
        else:
            print(f"    L{i}: {t}")

    print(f"Quantize Q{args.bits-args.frac}.{args.frac}")
    v, n_in, n_out = emit_module(model, layers, args.bits, args.frac, args.module)
    open(args.output, "w").write(v)
    print(f"Wrote {args.output} ({len(v)} bytes, {v.count(chr(10))} lines)")

    if not args.no_tb:
        shapes = infer_shapes(model, layers)
        np.random.seed(42)
        cases = []
        if shapes[0][1] > 1 or shapes[0][2] > 1:
            cases.append(("all_zeros", np.zeros(n_in)))
            cases.append(("all_half", np.full(n_in, 0.5)))
            cases.append(("random_1", np.random.randn(n_in) * 0.5))
        else:
            for _ in range(4):
                cases.append(("rand", np.random.randn(n_in)))

        vecs = []
        for name, raw in cases:
            q_in = quantize(raw, args.bits, args.frac).tolist()
            q_out = ref_forward(layers, shapes, q_in, args.bits, args.frac)
            vecs.append((q_in, q_out))
            print(f"  vector {name} -> {q_out[:4]}{'...' if len(q_out) > 4 else ''}")

        tb = args.output.replace(".v", "_tb.v")
        open(tb, "w").write(emit_tb(args.module, n_in, n_out, args.bits, args.frac, vecs))
        print(f"Wrote {tb} ({len(vecs)} vectors)")


if __name__ == "__main__":
    main()