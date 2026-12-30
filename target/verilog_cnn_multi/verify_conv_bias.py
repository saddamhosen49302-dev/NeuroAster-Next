import re
import subprocess
from pathlib import Path

SHIFT = 8

def read_hex_i16(path: Path):
    vals = []
    for line in path.read_text(encoding="ascii").splitlines():
        s = line.strip()
        if not s:
            continue
        v = int(s, 16)
        if v >= 0x8000:
            v -= 0x10000
        vals.append(v)
    return vals

def main():
    sim_dir = Path("target/verilog_cnn_multi")
    w_rom = read_hex_i16(sim_dir / "w_conv.hex")
    b_rom = read_hex_i16(sim_dir / "b_conv.hex")

    proc = subprocess.run(
        ["vvp", "sim_conv_bias_tb.vvp"],
        cwd=sim_dir, capture_output=True, text=True, check=True
    )

    pat = re.compile(r"CH=(\d+)\s*\|\s*W_ADDR=(\d+)\s*\|\s*MAC=(-?\d+)\s*\|\s*MAC_BIASED=(-?\d+)")
    rows = pat.findall(proc.stdout)
    if not rows:
        raise RuntimeError(f"No simulation output matched:\n{proc.stdout}")

    acc = 0
    max_mac_diff = 0
    max_bias_diff = 0
    for idx, (ch_s, w_s, mac_s, mb_s) in enumerate(rows):
        ch = int(ch_s)
        w_addr = int(w_s)
        k = idx % 4
        pixel = 120 + (k * 15) + (ch * 10)
        prod = pixel * w_rom[w_addr]
        acc = prod if k == 0 else (acc + prod)
        ref_biased = acc + (b_rom[ch] << SHIFT)

        rtl_mac = int(mac_s)
        rtl_mb = int(mb_s)
        d_mac = abs(rtl_mac - acc)
        d_mb = abs(rtl_mb - ref_biased)
        max_mac_diff = max(max_mac_diff, d_mac)
        max_bias_diff = max(max_bias_diff, d_mb)

    print(f"CHECKED={len(rows)} cycles (4 channels x 4 weights)")
    print(f"MAX_MAC_DIFF={max_mac_diff} | MAX_BIASED_DIFF={max_bias_diff}")
    print("STATUS:", "PASS (bit-exact)" if (max_mac_diff == 0 and max_bias_diff == 0) else "MISMATCH")

if __name__ == "__main__":
    main()
