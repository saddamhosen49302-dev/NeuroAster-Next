fn main() {
    let mut count: i64 = 0;
    let mut i: i64 = 0;
    while i < 5_000_000 {
        if i >= 0 {
            if i >= 10 {
                if i >= 100 {
                    if i >= 1000 {
                        if i >= 10000 { count += 1; } else { count += 2; }
                    } else { count += 3; }
                } else { count += 4; }
            } else { count += 5; }
        }
        i += 1;
    }
    std::process::exit(count as i32);
}
