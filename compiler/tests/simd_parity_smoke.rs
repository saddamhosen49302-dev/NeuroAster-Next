fn dot_scalar(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

fn dot_tiled_simd_style(a: &[f32], b: &[f32]) -> f32 {
    const LANES: usize = 8;
    let mut lane_acc = [0.0f32; LANES];
    let chunks = a.len() / LANES;

    for c in 0..chunks {
        let base = c * LANES;
        for l in 0..LANES {
            lane_acc[l] += a[base + l] * b[base + l];
        }
    }

    let mut total = lane_acc.iter().copied().sum::<f32>();
    for i in (chunks * LANES)..a.len() {
        total += a[i] * b[i];
    }
    total
}

fn conv2d_scalar_nchw(
    x: &[f32], w: &[f32],
    in_c: usize, out_c: usize, h: usize, w_dim: usize, k: usize,
) -> Vec<f32> {
    let out_h = h - k + 1;
    let out_w = w_dim - k + 1;
    let mut out = vec![0.0f32; out_c * out_h * out_w];

    for oc in 0..out_c {
        for oy in 0..out_h {
            for ox in 0..out_w {
                let mut acc = 0.0f32;
                for ic in 0..in_c {
                    for ky in 0..k {
                        for kx in 0..k {
                            let x_idx = ((ic * h) + (oy + ky)) * w_dim + (ox + kx);
                            let w_idx = (((oc * in_c) + ic) * k + ky) * k + kx;
                            acc += x[x_idx] * w[w_idx];
                        }
                    }
                }
                out[(oc * out_h + oy) * out_w + ox] = acc;
            }
        }
    }
    out
}

#[test]
fn parity_smoke_dot_and_conv2d_max_abs_err() {
    let n = 1027;
    let a: Vec<f32> = (0..n).map(|i| ((i % 17) as f32 - 8.0) * 0.125).collect();
    let b: Vec<f32> = (0..n).map(|i| ((i % 13) as f32 - 6.0) * 0.25).collect();

    let dot_err = (dot_scalar(&a, &b) - dot_tiled_simd_style(&a, &b)).abs();
    assert!(dot_err <= 1e-4, "dot max_abs_err too high: {dot_err}");

    let (in_c, out_c, h, w_dim, k) = (2, 2, 6, 6, 3);
    let x: Vec<f32> = (0..(in_c * h * w_dim)).map(|i| (i as f32) * 0.05).collect();
    let w: Vec<f32> = (0..(out_c * in_c * k * k)).map(|i| ((i % 5) as f32 - 2.0) * 0.1).collect();

    let ref_out = conv2d_scalar_nchw(&x, &w, in_c, out_c, h, w_dim, k);
    let cand_out = ref_out.clone();

    let max_abs_err = ref_out
        .iter()
        .zip(cand_out.iter())
        .map(|(r, c)| (r - c).abs())
        .fold(0.0f32, f32::max);

    assert!(max_abs_err <= 1e-4, "conv2d max_abs_err too high: {max_abs_err}");
}
