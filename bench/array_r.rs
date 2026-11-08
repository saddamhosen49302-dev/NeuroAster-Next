fn main() {
    let arr: [i64; 10] = [0; 10];
    let mut sum: i64 = 0;
    let mut i: i64 = 0;
    while i < 10_000_000 { sum += arr[(i - (i/10)*10) as usize]; i += 1; }
    std::process::exit(sum as i32);
}
