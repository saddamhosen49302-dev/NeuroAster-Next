use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
enum Op {
    Init(usize),
    Move(usize, usize),
    BorrowShared(usize, usize),
    BorrowMut(usize, usize),
    ReadRef(usize),
    Drop(usize),
}

struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn gen_range(&mut self, n: usize) -> usize {
        (self.next_u64() as usize) % n.max(1)
    }
}

fn gen_ops(rng: &mut Rng, slots: usize, len: usize) -> Vec<Op> {
    let mut ops = Vec::with_capacity(len + slots);
    for s in 0..slots {
        ops.push(Op::Init(s));
    }
    for _ in 0..len {
        let a = rng.gen_range(slots);
        let b = rng.gen_range(slots);
        let op = match rng.gen_range(6) {
            0 => Op::Init(a),
            1 => Op::Move(a, b),
            2 => Op::BorrowShared(a, b),
            3 => Op::BorrowMut(a, b),
            4 => Op::ReadRef(a),
            _ => Op::Drop(a),
        };
        ops.push(op);
    }
    ops
}

fn emit_c_twin(slots: usize, ops: &[Op]) -> String {
    let mut out = String::from(
        "#include <stdlib.h>\n#include <stdio.h>\nint main(void) {\n",
    );
    for s in 0..slots {
        out.push_str(&format!("  int *s{s} = (int*)malloc(sizeof(int)); *s{s} = {s};\n"));
    }
    for op in ops {
        match *op {
            Op::Init(a) => {
                out.push_str(&format!("  if (!s{a}) {{ s{a} = (int*)malloc(sizeof(int)); *s{a} = 1; }}\n"));
            }
            Op::Move(a, b) => {
                out.push_str(&format!("  free(s{b}); s{b} = s{a}; s{a} = NULL;\n"));
            }
            Op::BorrowShared(a, _b) | Op::BorrowMut(a, _b) => {
                out.push_str(&format!("  if (s{a}) {{ volatile int v = *s{a}; (void)v; (void)_b; }}\n"));
            }
            Op::ReadRef(a) => {
                out.push_str(&format!("  volatile int r = *s{a}; (void)r;\n"));
            }
            Op::Drop(a) => {
                out.push_str(&format!("  free(s{a}); s{a} = NULL;\n"));
            }
        }
    }
    for s in 0..slots {
        out.push_str(&format!("  free(s{s});\n"));
    }
    out.push_str("  return 0;\n}\n");
    out
}

fn run_cmd(mut cmd: Command, timeout: Duration) -> Result<(i32, String), String> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let start = Instant::now();
    loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            let output = child.wait_with_output().map_err(|e| e.to_string())?;
            let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&output.stderr));
            return Ok((st.code().unwrap_or(-1), text));
        }
        if start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err("timeout".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn main() {
    let seeds: u64 = env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(50);
    let cc = env::var("ASTERC_FUZZ_CC").unwrap_or_else(|_| "clang".to_string());
    let out_dir = PathBuf::from("target/fuzz-failures");
    let _ = fs::create_dir_all(&out_dir);

    let mut failures = 0_u64;
    for seed in 1..=seeds {
        let mut rng = Rng(seed);
        let ops = gen_ops(&mut rng, 3, 12);
        let c_src = emit_c_twin(3, &ops);
        let c_path = out_dir.join(format!("seed_{seed}.c"));
        let exe_path = out_dir.join(format!("seed_{seed}.exe"));
        let _ = fs::write(&c_path, c_src);

        let mut build = Command::new(&cc);
        build.args([
            "-O1",
            "-g",
            "-fno-omit-frame-pointer",
            "-fsanitize=address,undefined",
            c_path.to_str().unwrap_or("seed.c"),
            "-o",
            exe_path.to_str().unwrap_or("seed.exe"),
        ]);
        if let Ok((code, log)) = run_cmd(build, Duration::from_secs(10)) {
            if code != 0 {
                failures += 1;
                let _ = fs::write(out_dir.join(format!("build_fail_{seed}.txt")), log);
                continue;
            }
        } else {
            continue;
        }

        let mut run = Command::new(&exe_path);
        run.env("ASAN_OPTIONS", "halt_on_error=1:detect_leaks=0");
        if let Ok((code, log)) = run_cmd(run, Duration::from_secs(3)) {
            if code != 0 {
                failures += 1;
                let _ = fs::write(out_dir.join(format!("asan_fail_{seed}.txt")), log);
            }
        }
    }
    println!("done seeds={seeds} failures={failures}");
}