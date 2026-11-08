#[inline] fn id<T>(x: T) -> T { x }
#[inline] fn add<T: std::ops::Add<Output = T>>(x: T, y: T) -> T { x + y }
fn main() {
    let mut sum: i64 = 0;
    let mut i: i64 = 0;
    while i < 5_000_000 { sum = add(sum, id(i)); i += 1; }
    std::process::exit(sum as i32);
}
