fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 0;
    while i < 5_000_000 {
        let x: i64 = i; let y: i64 = -i;
        let ax = if x > 0 { x } else { -x };
        let ay = if y > 0 { y } else { -y };
        sum += ax + ay;
        i += 1;
    }
    std::process::exit(sum as i32);
}
