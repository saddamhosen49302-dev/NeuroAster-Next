use aster_compiler::parser::parse_source;
use aster_compiler::codegen::emit_wasm;

fn probe(name: &str, src: &str) {
    let file = match parse_source(src) { Ok(f) => f, Err(_) => { println!("[{}] PARSE FAIL", name); return; } };
    match emit_wasm(&file) {
        Ok(w) => println!("[{}] OK  ({} bytes)", name, w.len()),
        Err(d) => println!("[{}] ERR: {}", name, d[0].message),
    }
}

fn main() {
    probe("return_simple",  "fn main() -> int { return 42; }");
    probe("return_field",   "struct C { r: int } fn get(c: C) -> int { return c.r; } fn main() -> int { return 0; }");
    probe("return_generic", "fn add<T>(x: T, y: T) -> T { return x + y; } fn main() -> int { return add(5, 10); }");
    probe("baseline_tail",  "fn add(a: int, b: int) -> int { a + b }");
}
