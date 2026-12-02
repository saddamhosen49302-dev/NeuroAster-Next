//! End-to-end integration tests.
//!
//! These run the FULL pipeline: parse -> sema -> codegen.
//! Unlike `src/codegen/tests.rs` (parse + emit only), these catch
//! semantic bugs that unit tests miss (e.g., unknown type registration,
//! path resolution issues, return-type mismatches).

use aster_compiler::codegen::{
    emit_avr, emit_c, emit_llvm, emit_plc_st, emit_verilog, emit_wasm,
};
use aster_compiler::parser::parse_source;
use aster_compiler::sema::check;

fn full_c(src: &str) -> String {
    let file = parse_source(src).expect("parse error");
    check(&file).unwrap_or_else(|d| panic!("sema errors: {:#?}", d));
    emit_c(&file).unwrap_or_else(|d| panic!("C codegen errors: {:#?}", d))
}

fn full_verilog(src: &str) -> String {
    let file = parse_source(src).expect("parse error");
    check(&file).unwrap_or_else(|d| panic!("sema errors: {:#?}", d));
    emit_verilog(&file).unwrap_or_else(|d| panic!("verilog errors: {:#?}", d))
}

fn full_llvm(src: &str) -> String {
    let file = parse_source(src).expect("parse error");
    check(&file).unwrap_or_else(|d| panic!("sema errors: {:#?}", d));
    emit_llvm(&file).unwrap_or_else(|d| panic!("llvm errors: {:#?}", d))
}

fn full_plc(src: &str) -> String {
    let file = parse_source(src).expect("parse error");
    check(&file).unwrap_or_else(|d| panic!("sema errors: {:#?}", d));
    emit_plc_st(&file).unwrap_or_else(|d| panic!("plc errors: {:#?}", d))
}

fn full_avr(src: &str) -> String {
    let file = parse_source(src).expect("parse error");
    check(&file).unwrap_or_else(|d| panic!("sema errors: {:#?}", d));
    emit_avr(&file).unwrap_or_else(|d| panic!("avr errors: {:#?}", d))
}

fn full_wasm(src: &str) -> String {
    let file = parse_source(src).expect("parse error");
    check(&file).unwrap_or_else(|d| panic!("sema errors: {:#?}", d));
    emit_wasm(&file).unwrap_or_else(|d| panic!("wasm errors: {:#?}", d))
}

fn sema_err(src: &str) -> bool {
    let file = match parse_source(src) {
        Ok(f) => f,
        Err(_) => return true,
    };
    check(&file).is_err()
}

// ================================================================
// C backend — full pipeline
// ================================================================

#[test]
fn e2e_c_hello_world() {
    let c = full_c(r#"fn main() -> int { return 0; }"#);
    assert!(c.contains("int main"), "got:\n{}", c);
    assert!(c.contains("return 0;"), "got:\n{}", c);
}

#[test]
fn e2e_c_struct() {
    let c = full_c(r#"
        struct Point { x: int, y: int }
        fn main() -> int {
            let p = Point { x: 1, y: 2 };
            return p.x + p.y;
        }
    "#);
    assert!(c.contains("typedef struct"), "got:\n{}", c);
    assert!(c.contains("p.x"), "got:\n{}", c);
}

#[test]
fn e2e_c_enum_match() {
    let c = full_c(r#"
        enum Color { Red, Green, Blue }
        fn f(c: Color) -> int {
            match c {
                Color::Red => 0,
                Color::Green => 1,
                Color::Blue => 2
            }
        }
        fn main() -> int { return 0; }
    "#);
    assert!(c.contains("Color_Red"), "got:\n{}", c);
    assert!(c.contains("Color_Green"), "got:\n{}", c);
    assert!(c.contains("Color_Blue"), "got:\n{}", c);
}

#[test]
fn e2e_c_match_binding_guard() {
    let c = full_c(r#"
        fn f(x: int) -> string {
            match x {
                n if n < 0 => "neg",
                n if n > 0 => "pos",
                _ => "zero"
            }
        }
    "#);
    assert!(c.contains("(x < 0)"), "got:\n{}", c);
    assert!(c.contains("(x > 0)"), "got:\n{}", c);
}

#[test]
fn e2e_c_string_heap_raii() {
    let c = full_c(r#"
        fn main() -> int {
            let s = "hello";
            print(s);
            return 0;
        }
    "#);
    assert!(c.contains("aster_strdup"), "got:\n{}", c);
    assert!(c.contains("free(s)"), "got:\n{}", c);
}

#[test]
fn e2e_c_struct_field_move() {
    let c = full_c(r#"
        struct P { name: string }
        fn main() -> int {
            let p = P { name: "bob" };
            let n = p.name;
            print(n);
            return 0;
        }
    "#);
    assert!(c.contains("p.name = NULL"), "got:\n{}", c);
    assert!(c.contains("free(n)"), "got:\n{}", c);
}

#[test]
fn e2e_c_nested_destructure() {
    let c = full_c(r#"
        struct A { st: string }
        struct P { addr: A }
        fn main() -> int {
            let p = P { addr: A { st: "main" } };
            let P { addr: A { st } } = p;
            print(st);
            return 0;
        }
    "#);
    assert!(c.contains("p.addr.st = NULL"), "got:\n{}", c);
}

#[test]
fn e2e_c_real_pointer() {
    let c = full_c(r#"
        fn double(x: &int) -> int { *x * 2 }
        fn main() -> int {
            let n = 21;
            return double(&n);
        }
    "#);
    assert!(c.contains("int64_t*"), "got:\n{}", c);
    assert!(c.contains("(&n)"), "got:\n{}", c);
    assert!(c.contains("(*x)"), "got:\n{}", c);
}

#[test]
fn e2e_c_explicit_lifetime() {
    let c = full_c(r#"
        fn id<'a>(x: &'a int) -> &'a int { x }
        fn main() -> int {
            let n = 5;
            let r = id(&n);
            return *r;
        }
    "#);
    assert!(c.contains("int64_t*"), "got:\n{}", c);
}

// ================================================================
// Sema rejections — full pipeline catches what unit tests miss
// ================================================================

#[test]
fn e2e_sema_reject_unknown_type() {
    assert!(
        sema_err(r#"struct P { x: Unknown } fn main() -> int { 0 }"#),
        "expected unknown type error"
    );
}

#[test]
fn e2e_sema_reject_use_after_move() {
    assert!(
        sema_err(r#"fn main() -> int { let s = "hi"; let t = s; print(s); return 0; }"#),
        "expected use-after-move error"
    );
}

#[test]
fn e2e_sema_reject_double_drop() {
    assert!(
        sema_err(r#"fn main() -> int { let s = "hi"; drop(s); drop(s); return 0; }"#),
        "expected double-drop error"
    );
}

#[test]
fn e2e_sema_reject_nonexhaustive_match() {
    assert!(
        sema_err(r#"
            enum Color { Red, Green, Blue }
            fn f(c: Color) -> int { match c { Color::Red => 0 } }
            fn main() -> int { 0 }
        "#),
        "expected non-exhaustive match error"
    );
}

#[test]
fn e2e_sema_reject_ref_return_mismatch() {
    assert!(
        sema_err(r#"fn f(x: &int) -> int { x } fn main() -> int { 0 }"#),
        "expected ref/return type mismatch"
    );
}

// ================================================================
// Verilog backend
// ================================================================

#[test]
fn e2e_verilog_basic_module() {
    let v = full_verilog(r#"
        module counter(input clk, output q) {
            always @(posedge clk) {
                assign q = 1;
            }
        }
    "#);
    assert!(v.contains("module counter"), "got:\n{}", v);
    assert!(v.contains("always"), "got:\n{}", v);
}

// ================================================================
// LLVM backend — non-empty output (maturity varies)
// ================================================================

#[test]
fn e2e_llvm_add_produces_ir() {
    let ll = full_llvm(r#"fn add(a: int, b: int) -> int { a + b }"#);
    assert!(!ll.is_empty(), "expected non-empty LLVM IR");
}

// ================================================================
// PLC backend
// ================================================================

#[test]
fn e2e_plc_ton_timer() {
    let st = full_plc(r#"
        module ctrl(input start, output motor) {
            ton t1(in = start, pt = 1000);
            assign motor = t1.q;
        }
    "#);
    assert!(st.contains("t1 : TON"), "got:\n{}", st);
    assert!(st.contains("t1.Q"), "got:\n{}", st);
}

#[test]
fn e2e_plc_sr_latch() {
    let st = full_plc(r#"
        module ctrl(input s, input r, output q) {
            sr m1(s1 = s, r = r);
            assign q = m1.q;
        }
    "#);
    assert!(st.contains("m1 : SR"), "got:\n{}", st);
    assert!(st.contains("m1.Q"), "got:\n{}", st);
}

// ================================================================
// AVR backend
// ================================================================

#[test]
fn e2e_avr_blink() {
    let ino = full_avr(r#"
        fn setup() { pin_mode(13, "out"); }
        fn loop() { digital_write(13, 1); delay_ms(1000); digital_write(13, 0); }
    "#);
    assert!(ino.contains("void setup"), "got:\n{}", ino);
    assert!(ino.contains("void loop"), "got:\n{}", ino);
    assert!(ino.contains("pinMode(13, OUTPUT)"), "got:\n{}", ino);
}

// ================================================================
// WASM backend
// ================================================================

#[test]
fn e2e_wasm_add() {
    let w = full_wasm(r#"fn add(a: int, b: int) -> int { a + b }"#);
    assert!(w.contains("(func $add"), "got:\n{}", w);
    assert!(w.contains("i64.add"), "got:\n{}", w);
}

#[test]
fn e2e_wasm_string_data() {
    let w = full_wasm(r#"fn f() { print("hi"); }"#);
    assert!(w.contains("(data"), "got:\n{}", w);
    assert!(w.contains("print_str"), "got:\n{}", w);
}

#[test]
fn e2e_verilog_ton_timer() {
    let v = full_verilog(r#"
        module m(input clk, input s, output q) {
            ton t1(in = s, pt = 100);
            assign q = t1.q;
        }
    "#);
    assert!(v.contains("module ton #(parameter PT=1000)"), "ton module missing, got:\n{}", v);
    assert!(v.contains("ton #(.PT(100)) t1"), "ton inst missing, got:\n{}", v);
    assert!(v.contains("wire t1_q;"), "wire decl missing, got:\n{}", v);
    assert!(v.contains("assign q = t1_q;"), "accessor rewrite missing, got:\n{}", v);
}

#[test]
fn e2e_verilog_ctu_sr() {
    let v = full_verilog(r#"
        module m(input clk, input p, input r, output q1, output q2) {
            ctu c1(cu = p, r = r, pv = 10);
            sr l1(s1 = p, r = r);
            assign q1 = c1.q;
            assign q2 = l1.q;
        }
    "#);
    assert!(v.contains("module ctu #(parameter PV=100)"), "ctu module, got:\n{}", v);
    assert!(v.contains("module sr("), "sr module, got:\n{}", v);
    assert!(v.contains("ctu #(.PV(10)) c1"), "ctu inst, got:\n{}", v);
    assert!(v.contains("sr l1"), "sr inst, got:\n{}", v);
}

#[test]
fn e2e_verilog_edge_pid() {
    let v = full_verilog(r#"
        module m(input clk, input btn, input [31:0] sp, input [31:0] pv, output e, output [31:0] c) {
            r_trig e1(clk = btn);
            f_trig e2(clk = btn);
            pid p1(sp = sp, pv = pv, kp = 1, ki = 1, kd = 0);
            assign e = e1.q;
            assign c = p1.q;
        }
    "#);
    assert!(v.contains("module r_trig("), "r_trig, got:\n{}", v);
    assert!(v.contains("module f_trig("), "f_trig, got:\n{}", v);
    assert!(v.contains("module pid #(parameter KP=1, KI=1, KD=0)"), "pid, got:\n{}", v);
    assert!(v.contains("r_trig e1"), "r_trig inst, got:\n{}", v);
    assert!(v.contains("pid #(.KP(1), .KI(1), .KD(0)) p1"), "pid inst, got:\n{}", v);
    assert!(v.contains("wire signed [31:0] p1_q;"), "signed wire, got:\n{}", v);
}

#[test]
fn e2e_verilog_async_reset() {
    let v = full_verilog(r#"
        module m(input clk, input rst, input d, output q) {
            always @(posedge clk or posedge rst) {
                if (rst) { assign q = 0; } else { assign q = d; }
            }
        }
    "#);
    assert!(v.contains("always @(posedge clk or posedge rst)"), "async reset missing:\n{}", v);
    assert!(v.contains("if ((rst))") || v.contains("if (rst)"), "reset condition missing:\n{}", v);
}

#[test]
fn e2e_avr_struct_var_type() {
    let ino = full_avr(r#"
        struct Point { x: int, y: int }
        fn setup() {
            let p = Point { x: 1, y: 2 };
            digital_write(p.x, p.y);
        }
        fn loop() { }
    "#);
    assert!(ino.contains("Point p = "), "struct var must be Point, not long:\n{}", ino);
    assert!(!ino.contains("long p = "), "must NOT be long:\n{}", ino);
}

#[test]
fn e2e_avr_array_literal() {
    let ino = full_avr(r#"
        fn setup() {
            let arr = [10, 20, 30];
            digital_write(13, arr[0]);
        }
        fn loop() { }
    "#);
    assert!(ino.contains("long arr[] = {") && ino.contains("10") && ino.contains("20") && ino.contains("30"), "array decl must use `long arr[]`:\n{}", ino);
    assert!(ino.contains("arr[0]"), "array index must emit `arr[0]`:\n{}", ino);
}

#[test]
fn e2e_plc_struct_typedef() {
    let st = full_plc(r#"
        struct Point { x: int, y: int }
        module m(input a, input b, output y) {
            assign y = Point { x: a, y: b };
        }
    "#);
    assert!(st.contains("TYPE Point : STRUCT"), "struct typedef missing:\n{}", st);
    assert!(st.contains("x : DWORD;"), "x field missing:\n{}", st);
    assert!(st.contains("y : DWORD;"), "y field missing:\n{}", st);
    assert!(st.contains("END_STRUCT END_TYPE"), "END_STRUCT missing:\n{}", st);
    assert!(st.contains("(x := a, y := b)"), "struct literal missing:\n{}", st);
}


#[test]
fn e2e_plc_array_and_neg() {
    let st = full_plc(r#"
        module m(input a, output y1, output y2) {
            assign y1 = [1, 2, 3];
            assign y2 = -a;
        }
    "#);
    assert!(st.contains("[1, 2, 3]"), "int array must emit as-is:\n{}", st);
    assert!(!st.contains("[TRUE"), "int 1 must not become TRUE:\n{}", st);
    assert!(st.contains("y2 := -a;"), "unary neg must emit -:\n{}", st);
}
#[test]
fn e2e_wasm_bind_pattern() {
    let wat = full_wasm(r#"
        fn main() -> int {
            let x = 42;
            return match x {
                y => y + 1,
            };
        }
    "#);
    assert!(wat.contains("(local $y i64)"), "bind local $y not declared:\n{}", wat);
    assert!(wat.contains("local.set $y"), "bind set missing:\n{}", wat);
}

#[test]
fn e2e_wasm_bind_pattern_multi_arm() {
    let wat = full_wasm(r#"
        fn main() -> int {
            let x = 5;
            return match x {
                0 => 100,
                y => y + 1,
            };
        }
    "#);
    assert!(wat.contains("(local $y i64)"), "bind local $y not declared:\n{}", wat);
    assert!(wat.contains("local.set $y"), "multi-arm bind set missing:\n{}", wat);
    assert!(wat.contains("i64.eq"), "literal arm compare missing:\n{}", wat);
}

#[test]
fn e2e_wasm_payload_enum() {
    let wat = full_wasm(r#"
        enum Opt { Some(int), None }
        fn main() -> int {
            let o = Opt::Some(42);
            return match o {
                Opt::Some(v) => v,
                Opt::None => 0,
            };
        }
    "#);
    assert!(wat.contains("call $bump_malloc"), "alloc missing:\n{}", wat);
    assert!(wat.contains("i32.store offset=0"), "tag store missing:\n{}", wat);
    assert!(wat.contains("i64.store offset=8"), "payload store missing:\n{}", wat);
    assert!(wat.contains("i32.load offset=0"), "tag load missing:\n{}", wat);
    assert!(wat.contains("i64.load offset=8"), "payload load missing:\n{}", wat);
    assert!(wat.contains("local.set $v"), "payload bind missing:\n{}", wat);
}

#[test]
fn e2e_wasm_array_literal() {
    let wat = full_wasm(r#"
        fn main() -> int {
            let arr = [10, 20, 30];
            return arr[1];
        }
    "#);
    assert!(wat.contains("i32.const 24"), "array size 24 missing:\n{}", wat);
    assert!(wat.contains("call $bump_malloc"), "alloc missing:\n{}", wat);
    assert!(wat.contains("i64.store offset=0"), "elem 0 store missing:\n{}", wat);
    assert!(wat.contains("i64.store offset=8"), "elem 1 store missing:\n{}", wat);
    assert!(wat.contains("i64.store offset=16"), "elem 2 store missing:\n{}", wat);
    assert!(wat.contains("i64.load"), "index load missing:\n{}", wat);
}

#[test]
fn e2e_wasm_ternary() {
    let wat = full_wasm(r#"
        fn main() -> int {
            let c = true;
            let a = 10;
            let b = 20;
            return if c { a } else { b };
        }
    "#);
    assert!(wat.contains("if (result i64)"), "ternary if missing:\n{}", wat);
    assert!(wat.contains("else"), "ternary else missing:\n{}", wat);
}

#[test]
fn e2e_wasm_nested_payload_construct() {
    let wat = full_wasm(r#"
        struct Point { x: int, y: int }
        enum Opt { Some(Point), None }
        fn main() -> int {
            let p = Point { x: 10, y: 20 };
            let o = Opt::Some(p);
            return 0;
        }
    "#);
    assert!(wat.contains("call $bump_malloc"), "bump_malloc missing:\n{}", wat);
    assert!(wat.contains("i32.store offset=0"), "tag store missing:\n{}", wat);
    assert!(wat.contains("i32.store offset=8"), "point pointer payload missing:\n{}", wat);
}

#[test]
fn e2e_wasm_enum_in_enum_construct() {
    let wat = full_wasm(r#"
        enum Inner { A, B }
        enum Outer { Wrap(Inner), Empty }
        fn main() -> int {
            let o = Outer::Wrap(Inner::A);
            return 0;
        }
    "#);
    assert!(wat.contains("i32.store offset=0"), "outer tag missing:\n{}", wat);
    assert!(wat.contains("i32.store offset=8"), "inner tag payload missing:\n{}", wat);
}

#[test]
fn e2e_wasm_extract_struct_payload() {
    let wat = full_wasm(r#"
        struct Point { x: int, y: int }
        enum Opt { Some(Point), None }
        fn main() -> int {
            let o = Opt::Some(Point { x: 10, y: 20 });
            return match o {
                Opt::Some(p) => p.x + p.y,
                Opt::None => 0,
            };
        }
    "#);
    assert!(wat.contains("(local $p i32)"), "p must be i32 pointer:\n{}", wat);
    assert!(wat.contains("local.set $p"), "bind set missing:\n{}", wat);
    assert!(wat.contains("i64.load offset=0"), "p.x load missing:\n{}", wat);
}

#[test]
fn e2e_c_real_http_get_and_post_localhost() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind localhost");
    let port = listener.local_addr().unwrap().port();

    // ব্যাকগ্রাউন্ড থ্রেডে ২টি রিকোয়েস্ট (১টি GET ও ১টি POST) হ্যান্ডেল করার জন্য মিনি HTTP সার্ভার
    let handle = thread::spawn(move || {
        for i in 0..2 {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 2048];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req_str = String::from_utf8_lossy(&buf[..n]);
                let body = if i == 0 {
                    assert!(req_str.starts_with("GET /hello HTTP/1.1"), "unexpected GET: {}", req_str);
                    "{\"msg\":\"hello_from_aster_server\"}"
                } else {
                    assert!(req_str.starts_with("POST /echo HTTP/1.1"), "unexpected POST: {}", req_str);
                    assert!(req_str.contains("{\"lang\":\"Aster\"}"), "missing POST body: {}", req_str);
                    "{\"created\":true}"
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        }
    });

    let src = format!(
        r#"
fn main() -> int {{
    let g = http_get("127.0.0.1", {port}, "/hello");
    let p = http_post("127.0.0.1", {port}, "/echo", "application/json", "{{\"lang\":\"Aster\"}}");
    print(g);
    print(p);
    return 0;
}}
"#,
        port = port
    );

    let ast = aster_compiler::parse_source(&src).expect("parse failed");

    let c_code = aster_compiler::codegen::emit_c(&ast).expect("emit_c failed");

    let tmp_dir = std::env::temp_dir().join(format!("aster_e2e_net_{}", port));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let c_file = tmp_dir.join("net_test.c");
    let exe_file = tmp_dir.join(if cfg!(windows) { "net_test.exe" } else { "net_test" });
    std::fs::write(&c_file, &c_code).expect("write c file");

    let compiler = if std::process::Command::new("gcc").arg("--version").output().is_ok() {
        "gcc"
    } else if std::process::Command::new("clang").arg("--version").output().is_ok() {
        "clang"
    } else {
        eprintln!("skipping e2e_c_real_http_get_and_post_localhost: no gcc/clang");
        return;
    };

    let mut cmd = std::process::Command::new(compiler);
    cmd.arg(&c_file).arg("-o").arg(&exe_file);
    #[cfg(windows)]
    cmd.arg("-lws2_32");

    let build = cmd.output().expect("run C compiler");
    assert!(
        build.status.success(),
        "C compile failed:\n{}",
        String::from_utf8_lossy(&build.stderr)
    );

    let run = std::process::Command::new(&exe_file).output().expect("run compiled binary");
    handle.join().expect("server thread panicked");
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        run.status.success(),
        "binary exited with error:\nstdout: {}\nstderr: {}",
        stdout,
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(stdout.contains("hello_from_aster_server"));
    assert!(stdout.contains("created"));
}

#[test]
fn e2e_c_real_websocket_handshake_and_echo() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::thread;
    use std::time::Duration;

    // একটি ফ্রি পোর্ট রিজার্ভ করে সাথে সাথে ছেড়ে দেওয়া যাতে Aster সার্ভার ওই পোর্টে লিসেন করতে পারে
    let probe = TcpListener::bind("127.0.0.1:0").expect("bind probe");
    let port = probe.local_addr().unwrap().port();
    drop(probe);

    let src = format!(
        r#"
fn main() -> int {{
    let srv = tcp_listen({port});
    let cli = tcp_accept(srv);
    let req = tcp_read(cli, 1024);
    let ok = ws_upgrade(cli, req);
    let incoming = ws_recv(cli);
    if ok {{
        ws_send(cli, incoming);
    }}
    tcp_close(cli);
    tcp_close(srv);
    return 0;
}}
"#,
        port = port
    );

    let ast = aster_compiler::parse_source(&src).expect("parse failed");
    let c_code = aster_compiler::codegen::emit_c(&ast).expect("emit_c failed");

    let tmp_dir = std::env::temp_dir().join(format!("aster_e2e_ws_{}", port));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let c_file = tmp_dir.join("ws_test.c");
    let exe_file = tmp_dir.join(if cfg!(windows) { "ws_test.exe" } else { "ws_test" });
    std::fs::write(&c_file, &c_code).expect("write c file");

    let compiler = if std::process::Command::new("gcc").arg("--version").output().is_ok() {
        "gcc"
    } else if std::process::Command::new("clang").arg("--version").output().is_ok() {
        "clang"
    } else {
        eprintln!("skipping e2e_c_real_websocket_handshake_and_echo: no gcc/clang");
        return;
    };

    let mut cmd = std::process::Command::new(compiler);
    cmd.arg(&c_file).arg("-o").arg(&exe_file);
    #[cfg(windows)]
    cmd.arg("-lws2_32");

    let build = cmd.output().expect("run C compiler");
    assert!(
        build.status.success(),
        "C compile failed:\n{}",
        String::from_utf8_lossy(&build.stderr)
    );

    let mut server_child = std::process::Command::new(&exe_file)
        .spawn()
        .expect("spawn Aster WS server");

    // সার্ভার লিসেন শুরু করার জন্য সামান্য অপেক্ষা করে RFC 6455 টেস্ট ভেক্টর দিয়ে কানেক্ট করা
    let mut client = None;
    for _ in 0..30 {
        if let Ok(s) = TcpStream::connect(("127.0.0.1", port)) {
            client = Some(s);
            break;
        }
        thread::sleep(Duration::from_millis(30));
    }
    let mut stream = client.expect("connect to Aster WS server");
    stream.set_read_timeout(Some(Duration::from_secs(3))).ok();

    // RFC 6455 Section 1.3 অফিসিয়াল হ্যান্ডশেক কী -> প্রত্যাশিত Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=
    let handshake = format!(
        "GET /chat HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n",
        port
    );
    stream.write_all(handshake.as_bytes()).expect("send handshake");

    let mut resp_buf = [0u8; 512];
    let n = stream.read(&mut resp_buf).expect("read handshake response");
    let resp_str = String::from_utf8_lossy(&resp_buf[..n]);
    assert!(resp_str.contains("101 Switching Protocols"), "bad status: {}", resp_str);
    assert!(
        resp_str.contains("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo="),
        "bad SHA-1/Base64 accept key: {}",
        resp_str
    );

    // ক্লায়েন্ট থেকে Masked Text Frame ("Hello Aster WS") পাঠানো
    let msg = b"Hello Aster WS";
    let mask = [0x12u8, 0x34u8, 0x56u8, 0x78u8];
    let mut frame = vec![0x81u8, 0x80u8 | (msg.len() as u8)];
    frame.extend_from_slice(&mask);
    for (i, b) in msg.iter().enumerate() {
        frame.push(b ^ mask[i % 4]);
    }
    stream.write_all(&frame).expect("send masked frame");

    // Aster সার্ভারের পাঠানো Unmasked Echo Frame পড়া
    let mut echo_hdr = [0u8; 2];
    stream.read_exact(&mut echo_hdr).expect("read echo header");
    assert_eq!(echo_hdr[0], 0x81);
    let echo_len = (echo_hdr[1] & 0x7F) as usize;
    let mut echo_body = vec![0u8; echo_len];
    stream.read_exact(&mut echo_body).expect("read echo payload");
    assert_eq!(String::from_utf8_lossy(&echo_body), "Hello Aster WS");

    let status = server_child.wait().expect("wait Aster WS server");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    assert!(status.success());
}