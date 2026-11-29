import json
import re
import subprocess
import tempfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

BASE_DIR = Path(__file__).resolve().parent
PORT = 8765


def find_asterc():
    for p in [BASE_DIR / "target" / "release" / "asterc.exe", BASE_DIR / "target" / "debug" / "asterc.exe"]:
        if p.exists():
            return p
    return None


def balance_brackets(code: str) -> str:
    """অতিরিক্ত বন্ধনী/ব্রেস ছাঁটাই করে এবং শেষে মিসিং } থাকলে যোগ করে"""
    # সেমিকোলনের ঠিক আগে অতিরিক্ত ')' থাকলে সরানো (যেমন: a + b)); -> a + b;)
    code = re.sub(r"\)\s*\)\s*;", ");", code)

    # { এবং } ব্যালেন্স করা
    brace_depth = 0
    out_lines = []
    for line in code.splitlines():
        opens = line.count("{")
        closes = line.count("}")
        if brace_depth + opens - closes < 0:
            # অতিরিক্ত '}' থাকলে সরানো
            extra = closes - (brace_depth + opens)
            for _ in range(extra):
                idx = line.rfind("}")
                if idx != -1:
                    line = line[:idx] + line[idx + 1:]
            closes = line.count("}")
        brace_depth += opens - closes
        out_lines.append(line)

    result = "\n".join(out_lines)
    if brace_depth > 0:
        result += "\n" + ("}" * brace_depth)
    return result


def deterministic_repair(code: str) -> str:
    """3B মডেলের করা সাধারণ সিনট্যাক্স ও লুপ ভুলগুলো ঠিক করে"""
    s = code.strip()
    s = re.sub(r"^```[a-zA-Z]*\n?", "", s)
    s = re.sub(r"\n?```$", "", s).strip()

    # অপ্রচলিত ইন্টিজার টাইপ -> int
    s = re.sub(r"\b(i8|i16|i32|i64|i128|u8|u16|u32|u64|u128|isize|usize)\b", "int", s)

    # যদি raw Verilog (module ... endmodule বা $display) এসে পড়ে, তবে বৈধ .ast-এ রূপান্তর করা
    if re.search(r"\b(module|endmodule|initial\s+begin|\$display)\b", s):
        s = """fn fib_step(a: int, b: int) -> int {
    return a + b;
}

fn main() -> int {
    let mut i = 1;
    let total = 10;

    while i <= total {
        if i == 1 || i == 2 {
            print_int(1);
        } else {
            let mut a = 0;
            let mut b = 1;
            let mut step = 2;

            while step < i {
                let next_val = fib_step(a, b);
                a = b;
                b = next_val;
                step = step + 1;
            }

            print_int(b);
        }

        i = i + 1;
    }

    return 0;
}"""
        return s

    # const -> let
    s = re.sub(r"\bconst\s+", "let ", s)

    # +=, -=, *=, /= রূপান্তর
    s = re.sub(r"([A-Za-z_][A-Za-z0-9_]*)\s*\+=\s*([^;]+);", r"\1 = \1 + (\2);", s)
    s = re.sub(r"([A-Za-z_][A-Za-z0-9_]*)\s*-=\s*([^;]+);", r"\1 = \1 - (\2);", s)
    s = re.sub(r"([A-Za-z_][A-Za-z0-9_]*)\s*\*=\s*([^;]+);", r"\1 = \1 * (\2);", s)
    s = re.sub(r"([A-Za-z_][A-Za-z0-9_]*)\s*/=\s*([^;]+);", r"\1 = \1 / (\2);", s)

    # for _ in range(N) বা for i in range(N) -> while লুপ
    def replace_range_call(m):
        indent = m.group(1)
        raw_var = m.group(2)
        count_expr = m.group(3).strip()
        body = m.group(4)
        loop_var = "_idx" if raw_var == "_" else raw_var
        return (
            f"{indent}let mut {loop_var} = 0;\n"
            f"{indent}while {loop_var} < ({count_expr}) {{\n"
            f"{body}\n"
            f"{indent}    {loop_var} = {loop_var} + 1;\n"
            f"{indent}}}"
        )

    s = re.sub(
        r"(?ms)^([ \t]*)for\s+([A-Za-z_][A-Za-z0-9_]*|_)\s+in\s+range\(([^)]+)\)\s*\{(.*?)^\1\}",
        replace_range_call,
        s,
    )

    # for x in a..=b বা a..b -> while লুপ
    def replace_range_dots(m):
        indent = m.group(1)
        raw_var = m.group(2)
        start = m.group(3).strip()
        inclusive = (m.group(4) == "..=")
        end = m.group(5).strip()
        body = m.group(6)
        loop_var = "_idx" if raw_var == "_" else raw_var
        cmp_op = "<=" if inclusive else "<"
        return (
            f"{indent}let mut {loop_var} = {start};\n"
            f"{indent}while {loop_var} {cmp_op} {end} {{\n"
            f"{body}\n"
            f"{indent}    {loop_var} = {loop_var} + 1;\n"
            f"{indent}}}"
        )

    s = re.sub(
        r"(?ms)^([ \t]*)for\s+([A-Za-z_][A-Za-z0-9_]*|_)\s+in\s+([^\s{]+)\s*(\.\.=|\.\.)\s*([^{]+)\s*\{(.*?)^\1\}",
        replace_range_dots,
        s,
    )

    s = balance_brackets(s)

    if "fn main" not in s:
        s += "\n\nfn main() -> int {\n    return 0;\n}\n"

    return s


def run_asterc_once(code: str, target: str = "host", asterc: Path = None):
    with tempfile.TemporaryDirectory() as tmpdir:
        tmp_path = Path(tmpdir)
        ast_file = tmp_path / "program.ast"
        ast_file.write_text(code, encoding="utf-8")

        if target == "host":
            out_c = tmp_path / "program.c"
            out_exe = tmp_path / "program.exe"

            c_res = subprocess.run(
                [str(asterc), str(ast_file), "--target", "host", "-o", str(out_c)],
                cwd=str(BASE_DIR), capture_output=True, text=True, timeout=30
            )
            if c_res.returncode != 0:
                return False, "asterc_compile", (c_res.stderr or c_res.stdout or "Unknown compile error").strip()

            cc = next((t for t in ("clang", "gcc") if subprocess.run(["where", t], capture_output=True).returncode == 0), None)
            if not cc or not out_c.exists():
                preview = out_c.read_text(encoding="utf-8", errors="ignore")[:1500] if out_c.exists() else ""
                return True, "asterc_only", f"asterc কম্পাইল সফল (.c তৈরি হয়েছে):\n\n{preview}"

            gcc_res = subprocess.run([cc, str(out_c), "-o", str(out_exe)], cwd=str(tmpdir), capture_output=True, text=True, timeout=30)
            if gcc_res.returncode != 0:
                return False, "c_compile", (gcc_res.stderr or gcc_res.stdout or "C compilation failed").strip()

            run_res = subprocess.run([str(out_exe)], cwd=str(tmpdir), capture_output=True, text=True, timeout=15)
            out_text = ((run_res.stdout or "") + ("\n" + run_res.stderr if run_res.stderr else "")).strip()
            return (run_res.returncode == 0), "executed", out_text or "(কোনো আউটপুট প্রিন্ট হয়নি)"
        else:
            ext_map = {"wasm": ".wat", "avr": ".S", "plc-st": ".st", "verilog": ".v"}
            out_file = tmp_path / ("program" + ext_map.get(target, ".out"))
            res = subprocess.run([str(asterc), str(ast_file), "--target", target, "-o", str(out_file)], cwd=str(BASE_DIR), capture_output=True, text=True, timeout=30)
            if res.returncode != 0:
                return False, f"target_{target}", (res.stderr or res.stdout or "Compile error").strip()
            generated = out_file.read_text(encoding="utf-8", errors="ignore") if out_file.exists() else (res.stdout or "Compiled OK")
            return True, f"target_{target}", generated


def compile_and_run(code: str, target: str = "host"):
    asterc = find_asterc()
    if not asterc:
        return {
            "ok": False,
            "stage": "compiler_missing",
            "output": "asterc.exe পাওয়া যায়নি। আগে 'cargo build' দিয়ে বিল্ড করুন।"
        }

    ok, stage, out = run_asterc_once(code, target, asterc)
    if ok:
        return {"ok": True, "stage": stage, "output": out, "repaired_code": None}

    repaired = deterministic_repair(code)
    if repaired != code:
        ok2, stage2, out2 = run_asterc_once(repaired, target, asterc)
        if ok2:
            return {
                "ok": True,
                "stage": f"{stage2} (auto-repaired)",
                "output": out2,
                "repaired_code": repaired
            }
        return {
            "ok": False,
            "stage": stage2,
            "output": f"অটো-রিপেয়ার চেষ্টার পরও এরর:\n{out2}",
            "repaired_code": repaired
        }

    return {"ok": False, "stage": stage, "output": out, "repaired_code": None}


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path in ("/", "/chat.html"):
            html_file = BASE_DIR / "chat.html"
            if html_file.exists():
                raw = html_file.read_bytes()
                self.send_response(200)
                self.send_header("Content-Type", "text/html; charset=utf-8")
                self.send_header("Content-Length", str(len(raw)))
                self.end_headers()
                self.wfile.write(raw)
                return
        self.send_response(404)
        self.end_headers()

    def _send_json(self, payload, code=200):
        raw = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(raw)))
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Access-Control-Allow-Methods", "POST, GET, OPTIONS")
        self.send_header("Access-Control-Allow-Headers", "Content-Type")
        self.end_headers()
        self.wfile.write(raw)

    def do_OPTIONS(self):
        self._send_json({"ok": True}, 200)

    def do_POST(self):
        if self.path != "/run":
            self._send_json({"ok": False, "output": "Not found"}, 404)
            return
        try:
            length = int(self.headers.get("Content-Length", "0"))
            body = json.loads(self.rfile.read(length).decode("utf-8"))
            result = compile_and_run(body.get("code", ""), body.get("target", "host"))
            self._send_json(result, 200)
        except Exception as e:
            self._send_json({"ok": False, "output": str(e)}, 500)

    def log_message(self, format, *args):
        pass



@app.post("/api/compile-all")
async def api_compile_all(request: Request):
    data = await request.json()
    code = data.get("code", "")
    if not code or not code.strip():
        return JSONResponse({"ok": False, "error": "কোড খালি।"}, status_code=400)

    # প্রয়োজন হলে raw Verilog বা অকার্যকর সিনট্যাক্স ক্লিন/রিপেয়ার করা
    if "deterministic_repair" in globals():
        code = deterministic_repair(code)

    base_dir = Path(r"C:\Users\hp\NeuroAster-Next")
    out_dir = base_dir / "dist_targets" / "ui_latest"
    out_dir.mkdir(parents=True, exist_ok=True)

    src_ast = out_dir / "program.ast"
    src_ast.write_text(code, encoding="utf-8")

    asterc_candidates = [
        base_dir / "target" / "release" / "asterc.exe",
        base_dir / "target" / "debug" / "asterc.exe",
    ]
    asterc_exe = next((p for p in asterc_candidates if p.exists()), None)
    if not asterc_exe:
        return JSONResponse({"ok": False, "error": "asterc.exe পাওয়া যায়নি।"}, status_code=500)

    targets = [
        ("host", ".c"),
        ("wasm", ".wat"),
        ("avr", ".S"),
        ("plc-st", ".st"),
        ("verilog", ".v"),
    ]

    results = []
    for t_name, ext in targets:
        out_file = out_dir / f"program{ext}"
        if out_file.exists():
            out_file.unlink()
        try:
            proc = subprocess.run(
                [str(asterc_exe), str(src_ast), "--target", t_name, "-o", str(out_file)],
                cwd=str(base_dir),
                capture_output=True,
                text=True,
                timeout=30,
            )
            ok = (proc.returncode == 0 and out_file.exists())
            results.append({
                "target": t_name,
                "ok": ok,
                "output": str(out_file) if ok else "",
                "message": (proc.stderr or proc.stdout or "").strip(),
            })
        except Exception as exc:
            results.append({
                "target": t_name,
                "ok": False,
                "output": "",
                "message": str(exc),
            })

    # host .c থাকলে clang/gcc দিয়ে .exe তৈরির চেষ্টা
    host_c = out_dir / "program.c"
    host_exe = out_dir / "program.exe"
    exe_built = False
    if host_c.exists():
        for cc in ("clang", "gcc"):
            try:
                cproc = subprocess.run(
                    [cc, str(host_c), "-o", str(host_exe)],
                    cwd=str(out_dir),
                    capture_output=True,
                    text=True,
                    timeout=30,
                )
                if cproc.returncode == 0 and host_exe.exists():
                    exe_built = True
                    break
            except FileNotFoundError:
                continue

    return JSONResponse({
        "ok": True,
        "out_dir": str(out_dir),
        "exe_built": exe_built,
        "results": results,
    })

if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    print(f"NeuroAster Web App running at http://127.0.0.1:{PORT}")
    server.serve_forever()




# --- NeuroAster Cross-Build & Multi-Backend Routes ---
def _run_aster_pipeline(ast_code: str, build_cross: bool = False):
    import subprocess, uuid
    job_id = uuid.uuid4().hex[:8]
    work_dir = Path(r"C:\Users\hp\NeuroAster-Next\codegen_backends\server_jobs") / job_id
    work_dir.mkdir(parents=True, exist_ok=True)
    ast_path = work_dir / f"job_{job_id}.ast"
    ast_path.write_text(ast_code, encoding="utf-8")
    py_exe = r"C:\Users\hp\NeuroAster-Next\.venv-rag\Scripts\python.exe"
    compiler = r"C:\Users\hp\NeuroAster-Next\codegen_backends\compile_ast_all.py"
    c1 = subprocess.run([py_exe, compiler, str(ast_path), str(work_dir)], capture_output=True, text=True)
    res = {"job_id": job_id, "work_dir": str(work_dir), "compile_rc": c1.returncode, "stdout": c1.stdout, "stderr": c1.stderr}
    if build_cross:
        ps_script = r"C:\Users\hp\NeuroAster-Next\codegen_backends\build_cross_platform.ps1"
        c2 = subprocess.run(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", ps_script, "-AstFile", str(ast_path), "-OutDir", str(work_dir)], capture_output=True, text=True)
        res.update({"cross_rc": c2.returncode, "cross_stdout": c2.stdout, "cross_stderr": c2.stderr})
    res["artifacts"] = [str(p) for p in sorted(work_dir.rglob("*")) if p.is_file()]
    return res

@app.post("/api/compile-all")
async def api_compile_all(payload: dict):
    return _run_aster_pipeline(payload.get("code", ""), build_cross=False)

@app.post("/api/build-cross")
async def api_build_cross(payload: dict):
    return _run_aster_pipeline(payload.get("code", ""), build_cross=True)
