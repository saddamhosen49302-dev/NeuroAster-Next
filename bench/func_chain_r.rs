#[inline] fn h(x: i64) -> i64 { x + 1 }
#[inline] fn g(x: i64) -> i64 { x * 2 }
#[inline] fn f(x: i64) -> i64 { x - 3 }
fn main() {
    let mut sum: i64 = 0;
    let mut i: i64 = 0;
    while i < 5_000_000 { sum = f(g(h(sum))); i += 1; }
    std::process::exit(sum as i32);
}
