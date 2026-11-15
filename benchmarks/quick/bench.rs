fn sum_mod(n: i64) -> i64 {
    let mut s: i64 = 0;
    let mut i: i64 = 1;
    while i <= n { s = (s + i) % 1000003; i += 1; }
    s
}

fn nested(n: i64) -> i64 {
    let mut s: i64 = 0;
    let mut i: i64 = 0;
    while i < n {
        let mut j: i64 = 0;
        while j < n { s = (s + i * j) % 1000003; j += 1; }
        i += 1;
    }
    s
}

fn main() {
    let a = sum_mod(100_000_000);
    let b = nested(10_000);
    println!("{}", a);
    println!("{}", b);
}
