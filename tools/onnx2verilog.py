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

NOTE: Yosys synthesis options:
       synth (full ABC):   production-ready, ~15K cells, ~60s (cnn_small)
       synth -noabc:       fast (~40s), 2.7x MORE cells, iteration only
       Vivado/Quartus:     recommended for production (native opt)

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
    ports = []
    for i in range(n_input):
        ports.append(f"    input  wire signed [{bits-1}:0] x{i}")
    for j in range(n_output):
        ports.append(f"    output wire signed [{bits-1}:0] y{j}")
    lines.append(",\n".join(ports))
    lines.append(");")
    lines.append("")
    # Internal alias arrays (Yosys-friendly: unpacked arrays work internally)
    lines.append(f"    wire signed [{bits-1}:0] x [0:{n_input-1}];")
    for i in range(n_input):
        lines.append(f"    assign x[{i}] = x{i};")
    lines.append(f"    wire signed [{bits-1}:0] y [0:{n_output-1}];")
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

    lines.append("    // === Output tie-off (internal array y -> port yN) ===")
    for j in range(n_output):
        lines.append(f"    assign y[{j}] = {last_name}[{j}];")
    for j in range(n_output):
        lines.append(f"    assign y{j} = y[{j}];")
    lines.append("")
    lines.append("endmodule")
    return "\n".join(lines) + "\n", n_input, n_output


# ─── Reference (Python) implementations ─────────────────────────────
def ref_conv(in_q, C, H, W, layer, bits, frac, int8=False):
    Wt = layer["W"]
    Cout, Cin, KH, KW = Wt.shape
    sh, sw = layer["strides"]
    OH = (H - KH) // sh + 1
    OW = (W - KW) // sw + 1
    if int8:
        Wq = quantize(Wt, 8, 3)
        shift = 3
    else:
        Wq = quantize(Wt, bits, frac)
        shift = frac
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
                            acc += (int(Wq[oc, ic, ky, kx]) * inp) >> shift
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


def ref_fc(in_q, layer, bits, frac, int8=False):
    if int8:
        Wq = quantize(layer["W"], 8, 3)
        shift = 3
    else:
        Wq = quantize(layer["W"], bits, frac)
        shift = frac
    bq = quantize(layer["b"], bits, frac)
    act = layer["act"]
    out = []
    for j in range(Wq.shape[1]):
        acc = int(bq[j])
        for i in range(Wq.shape[0]):
            acc += (int(Wq[i, j]) * in_q[i]) >> shift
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

def ref_forward(layers, shapes, in_q, bits, frac, int8=False):
    cur = in_q
    for li, layer in enumerate(layers):
        t = layer["type"]
        C, H, W = shapes[li]
        if t == "Conv":
            cur = ref_conv(cur, C, H, W, layer, bits, frac, int8)
        elif t == "MaxPool":
            cur = ref_maxpool(cur, C, H, W, layer)
        elif t == "Flatten":
            pass
        elif t == "FC":
            cur = ref_fc(cur, layer, bits, frac, int8)
    return cur


def emit_tb(module_name, n_in, n_out, bits, frac, vectors):
    L = ["`timescale 1ns/1ps", f"module tb_{module_name};", ""]
    L.append(f"    reg signed [{bits-1}:0] x [0:{n_in-1}];")
    L.append(f"    wire signed [{bits-1}:0] y [0:{n_out-1}];")
    L.append("")
    L.append(f"    {module_name} DUT (")
    conns = [f"        .x{i}(x[{i}])" for i in range(n_in)] + [f"        .y{j}(y[{j}])" for j in range(n_out)]
    L.append(",\n".join(conns))
    L.append("    );")
    L.append("")
    L.append("    integer errors;")
    L.append("    initial begin")
    L.append("        errors = 0;")
    L.append(f"        $display(\"== {module_name} :: {len(vectors)} vectors ==\");")
    L.append('        $monitor("  [t=%0t] state=%d layer=%d mac=%d out=%d done=%b", $time, DUT.state, DUT.layer, DUT.mac_count, DUT.out_count, DUT.done);')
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


def emit_pipelined_module(model, layers, bits, frac, module_name, output_path=None, int8=False):
    """Time-multiplexed single-MAC pipelined emitter.
    int8=True: 8-bit weights (Q5.3), 16-bit activations (Q8.8).
    int8=False: 16-bit weights (Q8.8), 16-bit activations (Q8.8).
    """
    # Quantization parameters
    w_bits = 8 if int8 else bits
    w_frac = 3 if int8 else frac

    shapes = infer_shapes(model, layers)
    c0, h0, w0 = shapes[0]
    n_input = c0 * h0 * w0
    cN, hN, wN = shapes[-1]
    n_output = cN * hN * wN

    layer_params, all_w, all_b = [], [], []
    w_off, b_off = 0, 0
    for li, layer in enumerate(layers):
        t = layer["type"]; C, H, W = shapes[li]
        if t == "Conv":
            Wt = layer["W"]; Cout, Cin, KH, KW = Wt.shape
            Wq = quantize(Wt, w_bits, w_frac)
            bq = quantize(layer["b"], bits, frac)
            for oc in range(Cout):
                for ic in range(Cin):
                    for ky in range(KH):
                        for kx in range(KW):
                            all_w.append(int(Wq[oc, ic, ky, kx]))
            for oc in range(Cout): all_b.append(int(bq[oc]))
            SH, SW = layer["strides"]
            OH = (H - KH) // SH + 1; OW = (W - KW) // SW + 1
            layer_params.append({"type":"Conv","macs":Cin*KH*KW,"outs":Cout*OH*OW,
                "w_base":w_off,"b_base":b_off,"act":layer["act"],
                "cin":Cin,"cout":Cout,"kh":KH,"kw":KW,"h":H,"w":W,
                "oh":OH,"ow":OW,"sh":SH,"sw":SW})
            w_off += Cout*Cin*KH*KW; b_off += Cout
        elif t == "MaxPool":
            KH, KW = layer["kernel"]; SH, SW = layer["strides"]
            OH = (H - KH) // SH + 1; OW = (W - KW) // SW + 1
            layer_params.append({"type":"MaxPool","macs":KH*KW,"outs":C*OH*OW,
                "w_base":0,"b_base":0,"act":"Identity","kh":KH,"kw":KW,
                "h":H,"w":W,"oh":OH,"ow":OW,"sh":SH,"sw":SW,"c":C})
        elif t == "FC":
            Wq = quantize(layer["W"], w_bits, w_frac)
            bq = quantize(layer["b"], bits, frac)
            nin, nout = Wq.shape
            for j in range(nout):
                for i in range(nin):
                    all_w.append(int(Wq[i, j]))
            for j in range(nout): all_b.append(int(bq[j]))
            layer_params.append({"type":"FC","macs":nin,"outs":nout,
                "w_base":w_off,"b_base":b_off,"act":layer["act"],
                "nin":nin,"nout":nout})
            w_off += nin*nout; b_off += nout

    n_layers = len(layer_params)
    max_buf = max(n_input, max(p["outs"] for p in layer_params))
    use_final_buf_a = (n_layers % 2 == 0)

    one, two, half = 1<<frac, 2<<frac, 1<<(frac-1)
    act_map = {"Relu":0,"Identity":1,"Sigmoid":2,"Tanh":3}

    L = []
    L.append("// Auto-generated by onnx2verilog.py --pipelined")
    L.append(f"// Time-multiplexed single-MAC design, W=Q{w_bits-w_frac}.{w_frac} A=Q{bits-frac}.{frac}, {n_layers} layers")
    L.append(f"module {module_name} (")
    L.append("    input  wire                    clk,")
    L.append("    input  wire                    rst_n,")
    L.append("    input  wire                    start,")
    for i in range(n_input):
        L.append(f"    input  wire signed [{bits-1}:0] x{i},")
    for j in range(n_output):
        L.append(f"    output wire signed [{bits-1}:0] y{j},")
    L.append("    output reg                     done,")
    L.append("    output wire                    clk_en")
    L.append(");")

    # Internal aliases
    L.append(f"wire signed [{bits-1}:0] x [0:{n_input-1}];")
    for i in range(n_input):
        L.append(f"assign x[{i}] = x{i};")
    L.append(f"wire signed [{bits-1}:0] y [0:{n_output-1}];")
    for j in range(n_output):
        L.append(f"assign y{j} = y[{j}];")

    # Localparams
    L.append("localparam BITS = %d;" % bits)
    L.append("localparam FRAC = %d;" % frac)
    L.append("localparam W_BITS = %d;" % w_bits)
    L.append("localparam W_FRAC = %d;" % w_frac)
    L.append("localparam N_LAYERS = %d;" % n_layers)
    L.append("localparam TOTAL_W = %d;" % len(all_w))
    L.append("localparam TOTAL_B = %d;" % len(all_b))
    L.append("localparam MAX_BUF = %d;" % max_buf)

    # W register (uses W_BITS)
    L.append("reg signed [W_BITS-1:0] W [0:TOTAL_W-1];")
    L.append("reg signed [BITS-1:0] B [0:TOTAL_B-1];")
    L.append("reg signed [BITS-1:0] buf_a [0:MAX_BUF-1];")
    L.append("reg signed [BITS-1:0] buf_b [0:MAX_BUF-1];")

    # W/B init
    L.append("initial begin")
    for i, w in enumerate(all_w): L.append(f"    W[{i}] = {vlit(w, w_bits)};")
    for i, b in enumerate(all_b): L.append(f"    B[{i}] = {vlit(b, bits)};")
    L.append("end")

    # FSM state
    L.append("localparam ST_IDLE = 2'd0;")
    L.append("localparam ST_MAC  = 2'd1;")
    L.append("localparam ST_DONE = 2'd2;")
    L.append("reg [1:0] state;")
    L.append("reg [3:0] layer;")
    L.append("reg [15:0] mac_count, out_count;")
    L.append("reg signed [BITS-1:0] acc, pool_max;")
    L.append("reg [15:0] L_MACS, L_OUTS, L_W_BASE, L_B_BASE;")
    L.append("reg [15:0] L_CIN, L_COUT, L_KH, L_KW, L_H, L_W, L_OH, L_OW, L_SH, L_SW, L_C;")
    L.append("reg [3:0] L_TYPE, L_ACT;")
    L.append("always @* begin")
    L.append("    case (layer)")
    for li, pp in enumerate(layer_params):
        L.append(f"        4'd{li}: begin")
        L.append(f"            L_MACS={pp['macs']}; L_OUTS={pp['outs']}; L_W_BASE={pp['w_base']}; L_B_BASE={pp['b_base']}; L_ACT={act_map.get(pp['act'],1)};")
        if pp["type"] == "Conv":
            L.append(f"            L_TYPE=0; L_CIN={pp['cin']}; L_COUT={pp['cout']}; L_KH={pp['kh']}; L_KW={pp['kw']};")
            L.append(f"            L_H={pp['h']}; L_W={pp['w']}; L_OH={pp['oh']}; L_OW={pp['ow']}; L_SH={pp['sh']}; L_SW={pp['sw']}; L_C=1;")
        elif pp["type"] == "FC":
            L.append("            L_TYPE=1; L_CIN=1; L_COUT=1; L_KH=1; L_KW=1; L_H=1; L_W=1; L_OH=1; L_OW=1; L_SH=1; L_SW=1; L_C=1;")
        elif pp["type"] == "MaxPool":
            L.append(f"            L_TYPE=2; L_CIN=1; L_COUT=1; L_KH={pp['kh']}; L_KW={pp['kw']}; L_H={pp['h']}; L_W={pp['w']};")
            L.append(f"            L_OH={pp['oh']}; L_OW={pp['ow']}; L_SH={pp['sh']}; L_SW={pp['sw']}; L_C={pp['c']};")
        L.append("        end")
    L.append("        default: begin")
    L.append("            L_MACS=0; L_OUTS=0; L_W_BASE=0; L_B_BASE=0; L_CIN=1; L_COUT=1; L_KH=1; L_KW=1;")
    L.append("            L_H=1; L_W=1; L_OH=1; L_OW=1; L_SH=1; L_SW=1; L_C=1; L_TYPE=0; L_ACT=1;")
    L.append("        end")
    L.append("    endcase")
    L.append("end")

    # Address computation
    L.append("wire [15:0] d_oc = (L_OH*L_OW==0) ? 0 : out_count / (L_OH*L_OW);")
    L.append("wire [15:0] d_oy = (L_OW==0) ? 0 : (out_count / L_OW) % L_OH;")
    L.append("wire [15:0] d_ox = (L_OW==0) ? 0 : out_count % L_OW;")
    L.append("wire [15:0] d_ic = (L_KH*L_KW==0) ? 0 : mac_count / (L_KH*L_KW);")
    L.append("wire [15:0] d_ky = (L_KW==0) ? 0 : (mac_count / L_KW) % L_KH;")
    L.append("wire [15:0] d_kx = (L_KW==0) ? 0 : mac_count % L_KW;")
    L.append("wire [15:0] w_addr_conv = L_W_BASE + d_oc * L_MACS + mac_count;")
    L.append("wire [15:0] w_addr_fc   = L_W_BASE + out_count * L_MACS + mac_count;")
    L.append("wire [15:0] w_addr      = (L_TYPE==0) ? w_addr_conv : w_addr_fc;")
    L.append("wire [15:0] in_addr_conv = d_ic*(L_H*L_W) + (d_oy*L_SH+d_ky)*L_W + (d_ox*L_SW+d_kx);")
    L.append("wire [15:0] in_addr_fc   = mac_count;")
    L.append("wire [15:0] in_addr_pool_base = (out_count/(L_OH*L_OW))*(L_H*L_W) + ((out_count/L_OW)%L_OH)*L_SH*L_W + (out_count%L_OW)*L_SW;")
    L.append("wire [15:0] in_addr_pool = in_addr_pool_base + d_ky*L_W + d_kx;")
    L.append("wire [15:0] in_addr = (L_TYPE==0) ? in_addr_conv : (L_TYPE==1) ? in_addr_fc : in_addr_pool;")
    L.append("wire use_buf_a = (layer[0]==1'b0);")
    L.append("wire signed [BITS-1:0] in_val = use_buf_a ? buf_a[in_addr] : buf_b[in_addr];")

    # Bias indexing
    L.append("wire [15:0] bias_idx = (L_TYPE==0) ? d_oc : out_count;")
    L.append(f"wire signed [BITS-1:0] bias_val = (L_TYPE==2) ? {vlit(0, bits)} : B[L_B_BASE + bias_idx];")

    # Multiply: W_BITS × BITS
    L.append("wire signed [W_BITS-1:0] w_val = W[w_addr];")
    L.append("wire signed [W_BITS+BITS-1:0] prod_full = w_val * in_val;")
    L.append("wire signed [BITS-1:0] prod_shr = prod_full >>> W_FRAC;")

    # Next acc / activation
    L.append("wire signed [BITS-1:0] next_acc = (L_TYPE==2) ? ((mac_count==0) ? in_val : ((in_val > pool_max) ? in_val : pool_max)) : ((mac_count==0) ? (bias_val + prod_shr) : (acc + prod_shr));")
    L.append(f"wire signed [BITS-1:0] act_out = (L_ACT==0) ? ((next_acc>0) ? next_acc : {vlit(0,bits)}) :")
    L.append(f"    (L_ACT==2) ? ((next_acc >= {vlit(two,bits)}) ? {vlit(one,bits)} : (next_acc <= {vlit(-two,bits)}) ? {vlit(0,bits)} : {vlit(half,bits)} + (next_acc>>>2)) :")
    L.append(f"    (L_ACT==3) ? ((next_acc >= {vlit(two,bits)}) ? {vlit(one,bits)} : (next_acc <= {vlit(-two,bits)}) ? {vlit(-one,bits)} : (next_acc>>>1)) : next_acc;")

    L.append("wire last_mac = (mac_count == L_MACS - 1);")
    L.append("wire last_out = (out_count == L_OUTS - 1);")
    L.append("wire last_layer = (layer == N_LAYERS - 1);")

    # FSM
    L.append("integer i;")
    L.append("always @(posedge clk or negedge rst_n) begin")
    L.append("    if (!rst_n) begin")
    L.append("        state<=ST_IDLE; layer<=0; mac_count<=0; out_count<=0; acc<=0; pool_max<=0; done<=0;")
    L.append("    end else case (state)")
    L.append("        ST_IDLE: begin")
    L.append("            done<=0;")
    L.append("            if (start) begin")
    L.append(f"                for (i=0; i<{n_input}; i=i+1) buf_a[i] <= x[i];")
    L.append(f"                for (i={n_input}; i<MAX_BUF; i=i+1) buf_a[i] <= {vlit(0,bits)};")
    L.append("                layer<=0; mac_count<=0; out_count<=0; acc<=0; state<=ST_MAC;")
    L.append("            end")
    L.append("        end")
    L.append("        ST_MAC: begin")
    L.append("            acc <= next_acc;")
    L.append("            if (L_TYPE == 2) pool_max <= next_acc;")
    L.append("            if (last_mac) begin")
    L.append("                if (use_buf_a) buf_b[out_count] <= act_out;")
    L.append("                else           buf_a[out_count] <= act_out;")
    L.append("                mac_count <= 0;")
    L.append("                if (last_out) begin")
    L.append("                    if (last_layer) begin state<=ST_DONE; layer<=0; out_count<=0; end")
    L.append("                    else begin layer<=layer+1; out_count<=0; end")
    L.append("                end else begin out_count <= out_count + 1; end")
    L.append("            end else begin mac_count <= mac_count + 1; end")
    L.append("        end")
    L.append("        ST_DONE: begin done<=1; state<=ST_IDLE; end")
    L.append("    endcase")
    L.append("end")

    # Output tie-off
    L.append("")
    L.append("// Board-level clock gating: high during inference, low when idle")
    L.append("// Connect this to a clock buffer (BUFGCE/ICG) to stop clock tree")
    L.append("// during ST_IDLE. Real power saving: 5-100x depending on duty cycle.")
    L.append("assign clk_en = (state != ST_IDLE);")
    L.append("")
    L.append("genvar g;")
    L.append("generate")
    L.append(f"    for (g=0; g<{n_output}; g=g+1) begin : OUT_TIE")
    if use_final_buf_a: L.append("        assign y[g] = buf_a[g];")
    else: L.append("        assign y[g] = buf_b[g];")
    L.append("    end")
    L.append("endgenerate")
    L.append("endmodule")

    return "\n".join(L) + "\n", n_input, n_output



def emit_pipelined_tb(module_name, n_in, n_out, bits, frac, vectors):
    L = ["`timescale 1ns/1ps", f"module tb_{module_name};", ""]
    L.append("    reg clk, rst_n, start;")
    L.append(f"    reg signed [{bits-1}:0] x [0:{n_in-1}];")
    L.append(f"    wire signed [{bits-1}:0] y [0:{n_out-1}];")
    L.append("    wire done;")
    L.append(f"    {module_name} DUT (")
    conns = ["        .clk(clk)", "        .rst_n(rst_n)", "        .start(start)"]
    conns += [f"        .x{i}(x[{i}])" for i in range(n_in)]
    conns += [f"        .y{j}(y[{j}])" for j in range(n_out)]
    conns += ["        .done(done)"]
    L.append(",\n".join(conns))
    L.append("    );")
    L.append("    initial clk = 0;")
    L.append("    always #5 clk = ~clk;")
    L.append("    integer errors, timeout_cnt;")
    L.append("    initial begin")
    L.append("        rst_n = 0; start = 0; errors = 0;")
    L.append("        #20 rst_n = 1;")
    L.append("        #10;")
    L.append(f"        $display(\"== {module_name} :: {len(vectors)} vectors ==\");")
    L.append('        $monitor("  [t=%0t] state=%d layer=%d mac=%d out=%d done=%b", $time, DUT.state, DUT.layer, DUT.mac_count, DUT.out_count, DUT.done);')
    for ti, (inp, exp) in enumerate(vectors):
        for i, v in enumerate(inp): L.append(f"        x[{i}] = {vlit(v, bits)};")
        L.append("        @(negedge clk);")
        L.append("        start = 1;")
        L.append("        @(posedge clk);")
        L.append("        @(negedge clk);")
        L.append("        start = 0;")
        L.append("        timeout_cnt = 0;")
        L.append("        while (!done && timeout_cnt < 200000) begin @(posedge clk); timeout_cnt = timeout_cnt + 1; end")
        L.append("        if (timeout_cnt >= 200000) begin")
        L.append(f"            $display(\"  TIMEOUT v{ti+1}\"); errors = errors + 1;")
        L.append("        end else begin")
        L.append("            @(posedge clk);")
        for j, v in enumerate(exp):
            L.append(f"            if (y[{j}] !== {vlit(v, bits)}) begin")
            L.append(f"                $display(\"  FAIL[{ti+1}] y[{j}]: exp=%0d got=%0d\", {vlit(v, bits)}, y[{j}]);")
            L.append("                errors = errors + 1;")
            L.append("            end")
        L.append("        end")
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
    ap.add_argument("--pipelined", action="store_true", help="Time-multiplexed MAC")
    ap.add_argument("--int8", action="store_true", help="8-bit weights (Q4.4), 16-bit activations")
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
    if args.pipelined:
        v, n_in, n_out = emit_pipelined_module(model, layers, args.bits, args.frac, args.module, args.output, args.int8)
    else:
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
            q_out = ref_forward(layers, shapes, q_in, args.bits, args.frac, args.int8)
            vecs.append((q_in, q_out))
            print(f"  vector {name} -> {q_out[:4]}{'...' if len(q_out) > 4 else ''}")

        tb = args.output.replace(".v", "_tb.v")
        if args.pipelined:
            open(tb, "w").write(emit_pipelined_tb(args.module, n_in, n_out, args.bits, args.frac, vecs))
        else:
            open(tb, "w").write(emit_tb(args.module, n_in, n_out, args.bits, args.frac, vecs))
        print(f"Wrote {tb} ({len(vecs)} vectors)")


if __name__ == "__main__":
    main()