fn main() {
    let mut sum: i64 = 0;
    let mut i: i64 = 0;
    while i < 1000 {
        let mut j: i64 = 0;
        while j < 1000 {
            sum += i + j;
            j += 1;
        }
        i += 1;
    }
    std::process::exit(sum as i32);
}
