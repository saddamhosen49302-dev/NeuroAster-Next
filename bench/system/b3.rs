fn main() {
    let mut s = vec![0u8; 100000];
    for i in 0..100000 { s[i] = (65 + (i % 26)) as u8; }
    let mut sum: u64 = 0;
    for i in 0..100000 { sum += s[i] as u64; }
    std::process::exit((sum % 1000) as i32);
}