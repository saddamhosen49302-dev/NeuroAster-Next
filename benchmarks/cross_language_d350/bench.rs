fn main() {
    let d: f64 = 350.0;
    let r: f64 = d / 2.0;
    let pi: f64 = std::f64::consts::PI;
    let area = pi * r * r;
    let mut result: f64 = 0.0;
    let mut i: i64 = 0;
    while i < 10_000_000 {
        result += area / 1_000_000.0;
        i += 1;
    }
    println!("{:.6}", std::hint::black_box(result));
}
