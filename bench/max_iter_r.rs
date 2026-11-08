fn main() {
    let mut max: i64 = 0; let mut i: i64 = 0;
    while i < 10_000_000 {
        let v = (i * 7) % 99991;
        if v > max { max = v; }
        i += 1;
    }
    std::process::exit(max as i32);
}
