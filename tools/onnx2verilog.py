#!/usr/bin/env python3
"""
onnx2verilog.py - ONNX to synthesizable Verilog transpiler.

Pipeline:  ONNX model -> Verilog HDL -> FPGA/ASIC

Supported:
  Phase 1: MatMul (FC), Add, ReLU, Sigmoid, Tanh, Identity
  Phase 2: Conv2d 1->1 channel (sliding-window + adder tree),
           MaxPool (1 channel), Flatten, ReLU, Sigmoid, Tanh, Identity

Fixed-point Q-format with configurable width/fractional bits.
Auto-generated testbench with reference comparison.

Usage:
  python tools/onnx2verilog.py examples/xor.onnx -o xor_nn.v
  python tools/onnx2verilog.py examples/cnn_small.onnx -o cnn_small.v
  python tools/onnx2verilog.py model.onnx -o model.v --bits 16 --frac 8
"""
import argparse
import numpy as np
import onnx
from onnx import numpy_helper


def vlit(val, bits):
    """Verilog signed literal. Negative: -[width]'sd[abs] not [width]'sd-[val]."""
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
            b = init_dict[node.input[2]] if len(node.input) > 2 else np.zeros(W.shape[0])
            layers.append({"type": "Conv", "W": W, "b": b, "act": None})
        elif node.op_type == "MaxPool":
            kshape = [2, 2]
            for attr in node.attribute:
                if attr.name == "kernel_shape":
                    kshape = list(attr.ints)
            layers.append({"type": "MaxPool", "kernel": kshape})
        elif node.op_type == "Flatten":
            layers.append({"type": "Flatten"})
        elif node.op_type == "MatMul":
            cur_w = init_dict[node.input[1]]
        elif node.op_type == "Add" and cur_w is not None:
            layers.append({"type": "FC", "W": cur_w, "b": init_dict[node.input[1]], "act": None})
            cur_w = None
        elif node.op_type in ("Relu", "Sigmoid", "Tanh", "Identity"):
            if layers and layers[-1].get("act") is None:
                layers[-1]["act"] = node.op_type
    for layer in layers:
        if layer.get("act") is None and layer["type"] in ("Conv", "FC"):
            layer["act"] = "Identity"
    return layers


def infer_shapes(model, layers):
    """Walk layers to infer input/output flat sizes."""
    inp = model.graph.input[0]
    dims = [d.dim_value for d in inp.type.tensor_type.shape.dim]
    cur_size = 1
    for d in dims:
        cur_size *= d
    # Track spatial: assume (N,C,H,W) or (N,flat)
    cur_hw = None
    if len(dims) == 4:
        cur_hw = (dims[2], dims[3])  # H, W
    in_sizes = [cur_size]
    hw = cur_hw
    for layer in layers:
        t = layer["type"]
        if t == "Conv":
            KH, KW = layer["W"].shape[2], layer["W"].shape[3]
            n_out_ch = layer["W"].shape[0]
            if hw:
                h, w = hw
                h, w = h - KH + 1, w - KW + 1
                n = n_out_ch * h * w
                hw = (h, w) if n_out_ch == 1 else None
            else:
                n = cur_size
            cur_size = n
        elif t == "MaxPool":
            k = layer["kernel"][0]
            if hw:
                h, w = hw
                h, w = h // k, w // k
                cur_size = h * w
                hw = (h, w)
        elif t == "Flatten":
            hw = None  # after flatten, 1D
        elif t == "FC":
            cur_size = layer["W"].shape[1]
        in_sizes.append(cur_size)
    return in_sizes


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
    """Emit balanced binary adder tree from leaf expressions.
    Returns name of the root wire."""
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


def emit_conv_layer(lines, in_name, H, W, layer, prefix, bits, frac):
    """Sliding-window conv with multiplier + adder tree."""
    Wt = layer["W"]
    b = layer["b"]
    KH, KW = Wt.shape[2], Wt.shape[3]
    n_out_ch = Wt.shape[0]
    n_in_ch = Wt.shape[1]
    if n_in_ch != 1 or n_out_ch != 1:
        raise NotImplementedError(
            f"Multi-channel Conv not yet supported (in_ch={n_in_ch}, out_ch={n_out_ch}). "
            f"Phase 2 supports single-channel (MNIST-like) CNNs only. "
            f"Current model requires Phase 3 (multi-channel), ~2 sessions."
        )
    OH, OW = H - KH + 1, W - KW + 1
    n_out = OH * OW

    Wq = quantize(Wt[0, 0], bits, frac)
    bq = quantize(b, bits, frac)

    # Pre-declare output wires
    lines.append(f"    // === Conv2d: input {H}x{W} -> output {OH}x{OW}, kernel {KH}x{KW} ===")
    lines.append(f"    wire signed [{bits-1}:0] {prefix}_pre [0:{n_out-1}];")
    lines.append(f"    wire signed [{bits-1}:0] {prefix} [0:{n_out-1}];")

    # For each output position: gather products + adder tree
    for oy in range(OH):
        for ox in range(OW):
            o_idx = oy * OW + ox
            products = []

            for ky in range(KH):
                for kx in range(KW):
                    ki = ky * KW + kx
                    inp_idx = (oy + ky) * W + (ox + kx)
                    w = int(Wq[ky, kx])
                    if w == 0:
                        continue
                    pf = f"{prefix}_p{oy}_{ox}_{ki}_full"
                    ps = f"{prefix}_p{oy}_{ox}_{ki}"
                    lines.append(f"    wire signed [{2*bits-1}:0] {pf};")
                    lines.append(f"    assign {pf} = {vlit(w, bits)} * {in_name}[{inp_idx}];")
                    lines.append(f"    wire signed [{bits-1}:0] {ps};")
                    lines.append(f"    assign {ps} = {pf} >>> {frac};")
                    products.append(ps)

            # Bias is one leaf of the tree
            leaves = [vlit(int(bq[0]), bits)] + products
            root = emit_adder_tree(lines, leaves, f"{prefix}_a{oy}_{ox}", bits)
            lines.append(f"    assign {prefix}_pre[{o_idx}] = {root};")
            emit_activation(lines, f"{prefix}_pre[{o_idx}]", f"{prefix}[{o_idx}]", layer["act"], bits, frac)
        lines.append("")

    return OH, OW, n_out


def emit_maxpool(lines, in_name, H, W, k, prefix, bits):
    OH, OW = H // k, W // k
    n_out = OH * OW
    lines.append(f"    // === MaxPool {k}x{k}: {H}x{W} -> {OH}x{OW} ===")
    lines.append(f"    wire signed [{bits-1}:0] {prefix} [0:{n_out-1}];")
    for oy in range(OH):
        for ox in range(OW):
            o_idx = oy * OW + ox
            m = f"{prefix}_m{oy}_{ox}"
            vals = []
            for ky in range(k):
                for kx in range(k):
                    inp_idx = (oy * k + ky) * W + (ox * k + kx)
                    vals.append(f"{in_name}[{inp_idx}]")
            # Chain of ternaries (simplest for max)
            expr = vals[0]
            for v in vals[1:]:
                expr = f"({expr} > {v} ? {expr} : {v})"
            lines.append(f"    wire signed [{bits-1}:0] {m};")
            lines.append(f"    assign {m} = {expr};")
            lines.append(f"    assign {prefix}[{o_idx}] = {m};")
        lines.append("")
    return OH, OW, n_out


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


def emit_module(model, layers, bits, frac, module_name):
    # Infer input shape
    inp = model.graph.input[0]
    dims = [d.dim_value for d in inp.type.tensor_type.shape.dim]
    n_input = 1
    for d in dims:
        n_input *= d
    hw = (dims[2], dims[3]) if len(dims) == 4 else None

    # Infer final output size
    out = model.graph.output[0]
    odims = [d.dim_value for d in out.type.tensor_type.shape.dim]
    n_output = 1
    for d in odims:
        n_output *= d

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
    cur_n = n_input
    cur_hw = hw
    last_name = None

    for li, layer in enumerate(layers):
        t = layer["type"]
        prefix = f"l{li}"
        if t == "Conv":
            H, W = cur_hw
            OH, OW, n = emit_conv_layer(lines, cur_name, H, W, layer, prefix, bits, frac)
            cur_name, cur_n, cur_hw = prefix, n, (OH, OW)
        elif t == "MaxPool":
            H, W = cur_hw
            k = layer["kernel"][0]
            OH, OW, n = emit_maxpool(lines, cur_name, H, W, k, prefix, bits)
            cur_name, cur_n, cur_hw = prefix, n, (OH, OW)
        elif t == "Flatten":
            lines.append(f"    // === Flatten (identity, cur_n={cur_n}) ===")
            cur_hw = None
            # No actual change in wire name — just drop shape
        elif t == "FC":
            n = emit_fc(lines, cur_name, cur_n, layer, prefix, bits, frac)
            cur_name, cur_n, cur_hw = prefix, n, None
        last_name = cur_name

    # Tie outputs
    lines.append("    // === Output tie-off ===")
    for j in range(n_output):
        lines.append(f"    assign y[{j}] = {last_name}[{j}];")
    lines.append("")
    lines.append("endmodule")
    return "\n".join(lines) + "\n", n_input, n_output


def ref_conv(in_q, H, W, layer, bits, frac):
    Wt = layer["W"]
    b = layer["b"]
    KH, KW = Wt.shape[2], Wt.shape[3]
    OH, OW = H - KH + 1, W - KW + 1
    Wq = quantize(Wt[0, 0], bits, frac)
    bq = int(quantize(b, bits, frac)[0])
    act = layer["act"]
    out = []
    for oy in range(OH):
        for ox in range(OW):
            acc = bq
            for ky in range(KH):
                for kx in range(KW):
                    inp = in_q[(oy + ky) * W + (ox + kx)]
                    acc += (int(Wq[ky, kx]) * inp) >> frac
            if act == "Relu":
                acc = max(0, acc)
            out.append(acc)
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


def ref_forward(layers, in_q, hw, bits, frac):
    cur = in_q
    hw_cur = hw
    for layer in layers:
        t = layer["type"]
        if t == "Conv":
            H, W = hw_cur
            cur = ref_conv(cur, H, W, layer, bits, frac)
            KH, KW = layer["W"].shape[2], layer["W"].shape[3]
            hw_cur = (H - KH + 1, W - KW + 1)
        elif t == "MaxPool":
            H, W = hw_cur
            k = layer["kernel"][0]
            OH, OW = H // k, W // k
            mp = []
            for oy in range(OH):
                for ox in range(OW):
                    vals = [cur[(oy*k+ky)*W + (ox*k+kx)] for ky in range(k) for kx in range(k)]
                    mp.append(max(vals))
            cur, hw_cur = mp, (OH, OW)
        elif t == "Flatten":
            hw_cur = None
        elif t == "FC":
            cur = ref_fc(cur, layer, bits, frac)
            hw_cur = None
    return cur


def emit_tb(module_name, n_in, n_out, bits, frac, vectors):
    L = ["`timescale 1ns/1ps", f"module tb_{module_name};", ""]
    L.append(f"    reg signed [{bits-1}:0] x [0:{n_in-1}];")
    L.append(f"    wire signed [{bits-1}:0] y [0:{n_out-1}];")
    L.append("")
    L.append(f"    {module_name} DUT (.x(x), .y(y));")
    L.append("")
    L.append("    integer i, errors;")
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
            print(f"    L{i}: MaxPool k={l['kernel']}")
        else:
            print(f"    L{i}: {t}")

    print(f"Quantize Q{args.bits-args.frac}.{args.frac}")
    v, n_in, n_out = emit_module(model, layers, args.bits, args.frac, args.module)
    open(args.output, "w").write(v)
    print(f"Wrote {args.output}")

    if not args.no_tb:
        inp = model.graph.input[0]
        dims = [d.dim_value for d in inp.type.tensor_type.shape.dim]
        hw = (dims[2], dims[3]) if len(dims) == 4 else None

        np.random.seed(42)
        vecs = []
        cases = []
        if hw:
            # For CNN: use simple deterministic patterns
            cases.append(("all_zeros", np.zeros(n_in)))
            cases.append(("all_half", np.full(n_in, 0.5)))
            cases.append(("random_1", np.random.randn(n_in) * 0.5))
            cases.append(("random_2", np.random.randn(n_in) * 0.5))
        else:
            for _ in range(4):
                cases.append((f"rand", np.random.randn(n_in)))
        for name, raw in cases:
            q_in = quantize(raw, args.bits, args.frac).tolist()
            q_out = ref_forward(layers, q_in, hw, args.bits, args.frac)
            vecs.append((q_in, q_out))
            print(f"  vector {name} -> {q_out[:4]}{'...' if len(q_out) > 4 else ''}")

        tb = args.output.replace(".v", "_tb.v")
        open(tb, "w").write(emit_tb(args.module, n_in, n_out, args.bits, args.frac, vecs))
        print(f"Wrote {tb} ({len(vecs)} vectors)")


if __name__ == "__main__":
    main()