fn main() {
    let mut a = vec![0f32; 16384];
    let mut b = vec![0f32; 16384];
    let mut c = vec![0f32; 16384];
    for i in 0..16384 {
        a[i] = (i % 10) as f32 * 0.1;
        b[i] = ((i * 3) % 10) as f32 * 0.1;
    }
    for i in 0..128 {
        for j in 0..128 {
            let mut sum = 0f32;
            for k in 0..128 { sum += a[i*128+k] * b[k*128+j]; }
            c[i*128+j] = sum;
        }
    }
    std::process::exit(((c[8192] * 100.0) as i32) % 256);
}