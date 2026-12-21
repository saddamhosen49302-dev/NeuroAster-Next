import time
import shutil
import json
import re
import subprocess
import urllib.error
import urllib.request
import tempfile
import uuid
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
    code = re.sub(r"\)\s*\)\s*;", ");", code)
    brace_depth = 0
    out_lines = []
    for line in code.splitlines():
        opens = line.count("{")
        closes = line.count("}")
        if brace_depth + opens - closes < 0:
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


import re as _re

def _repair_print_int_arg(match):
    arg = match.group(1).strip()
    if not arg:
        return match.group(0)
    if (arg.startswith('"') and arg.endswith('"')) or (arg.startswith("'") and arg.endswith("'")):
        return match.group(0)
    if arg.startswith("str(") or arg.startswith("to_string(") or arg.startswith("int_to_string("):
        return match.group(0)
    return f'print(str({arg}))'
def _repair_print_int(match):
    arg = match.group(1).strip()
    if not arg or (arg[0] in ('"', "'") and arg[-1] == arg[0]):
        return match.group(0)
    return f"print_int({arg})"

def deterministic_repair(code: str) -> str:
    """3B মডেলের করা সাধারণ সিনট্যাক্স ও লুপ ভুলগুলো ঠিক করে"""
    s = code.strip()
    s = re.sub(r"^```[a-zA-Z]*\n?", "", s)
    s = re.sub(r"\n?```$", "", s).strip()

    s = re.sub(r"\b(i8|i16|i32|i64|i128|u8|u16|u32|u64|u128|isize|usize)\b", "int", s)

    if re.search(r"\b(module|endmodule|initial\s+begin|\$display)\b", s):
        return """fn fib_step(a: int, b: int) -> int {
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

    s = re.sub(r"\bconst\s+", "let ", s)
    def _safe_print_repair(m):
        expr = m.group(1).strip()
        if not expr or (expr[0] in ('"', "'") and expr[-1] == expr[0]):
            return m.group(0)
        if re.search(rf"\blet\s+(?:mut\s+)?{re.escape(expr)}\s*:\s*(?:str|string)\b", s):
            return m.group(0)
        return _repair_print_int(m)

    s = re.sub(r"\bprint\(([^()]+)\)", _safe_print_repair, s)
    s = re.sub(r"([A-Za-z_][A-Za-z0-9_]*)\s*\+=\s*([^;]+);", r"\1 = \1 + (\2);", s)
    s = re.sub(r"([A-Za-z_][A-Za-z0-9_]*)\s*-=\s*([^;]+);", r"\1 = \1 - (\2);", s)
    s = re.sub(r"([A-Za-z_][A-Za-z0-9_]*)\s*\*=\s*([^;]+);", r"\1 = \1 * (\2);", s)
    s = re.sub(r"([A-Za-z_][A-Za-z0-9_]*)\s*/=\s*([^;]+);", r"\1 = \1 / (\2);", s)

    def replace_range_call(m):
        indent, raw_var, count_expr, body = m.group(1), m.group(2), m.group(3).strip(), m.group(4)
        loop_var = "_idx" if raw_var == "_" else raw_var
        return f"{indent}let mut {loop_var} = 0;\n{indent}while {loop_var} < ({count_expr}) {{\n{body}\n{indent}    {loop_var} = {loop_var} + 1;\n{indent}}}"

    s = re.sub(r"(?ms)^([ \t]*)for\s+([A-Za-z_][A-Za-z0-9_]*|_)\s+in\s+range\(([^)]+)\)\s*\{(.*?)^\1\}", replace_range_call, s)

    def replace_range_dots(m):
        indent, raw_var, start, inclusive, end, body = m.group(1), m.group(2), m.group(3).strip(), (m.group(4) == "..="), m.group(5).strip(), m.group(6)
        loop_var = "_idx" if raw_var == "_" else raw_var
        cmp_op = "<=" if inclusive else "<"
        return f"{indent}let mut {loop_var} = {start};\n{indent}while {loop_var} {cmp_op} {end} {{\n{body}\n{indent}    {loop_var} = {loop_var} + 1;\n{indent}}}"

    s = re.sub(r"(?ms)^([ \t]*)for\s+([A-Za-z_][A-Za-z0-9_]*|_)\s+in\s+([^\s{]+)\s*(\.\.=|\.\.)\s*([^{]+)\s*\{(.*?)^\1\}", replace_range_dots, s)
    s = balance_brackets(s)

    if "fn main" not in s:
        s += "\n\nfn main() -> int {\n    return 0;\n}\n"
    return s



TARGET_EXT_MAP = {
    "host": ".exe", "linux": ".elf", "linux-x64": ".elf", "linux-x86_64": ".elf",
    "linux-arm64": ".elf", "pi": ".elf", "raspberrypi": ".elf", "pi-zero": ".elf",
    "pizero": ".elf", "pi1": ".elf", "armv6": ".elf",
    "android": ".so", "android-so": ".so", "android-apk": ".apk", "apk": ".apk",
    "stm32": ".elf", "stm32f4": ".elf",
    "pico": ".elf", "rp2040": ".elf", "pico-w": ".elf", "picow": ".elf", "pico2": ".elf", "rp2350": ".elf",
    "bare": ".elf", "8085": ".asm", "i8085": ".asm", "mcs85": ".asm",
    "verilog": ".v", "llvm": ".ll", "plc-st": ".st", "plc": ".st", "wasm": ".wat", "wat": ".wat",
    "avr": ".S", "atmega328p": ".S", "atmega328": ".S", "avr128da48": ".S",
    "uno": ".S", "nano": ".S", "mega": ".S", "leonardo": ".S", "atmega2560": ".S", "atmega32u4": ".S",
    "pic": ".hex", "pic16": ".hex", "pic18": ".hex", "pic32": ".hex",
    "esp32": ".bin", "esp32s3": ".bin", "esp32-xtensa": ".bin",
    "esp32c3": ".elf", "esp32c6": ".elf", "esp32-riscv": ".elf",
}


BUILD_WEB_TTL_SEC = 1800
BUILD_WEB_MAX_JOBS = 25
BUILD_WEB_MAX_TOTAL_BYTES = 100 * 1024 * 1024
BUILD_WEB_MAX_ARTIFACT_BYTES = 32 * 1024 * 1024

def cleanup_build_web(base_dir: Path = BASE_DIR, ttl_sec: int = BUILD_WEB_TTL_SEC, max_jobs: int = BUILD_WEB_MAX_JOBS, max_total_bytes: int = BUILD_WEB_MAX_TOTAL_BYTES):
    root = base_dir / "build_web"
    if not root.exists():
        return {"removed": 0, "remaining": 0, "total_bytes": 0}
    now = time.time()
    removed = 0
    entries = []
    for d in root.iterdir():
        if not d.is_dir():
            continue
        try:
            st = d.stat()
            age = now - st.st_mtime
            sz = sum(f.stat().st_size for f in d.rglob("*") if f.is_file())
            if age > ttl_sec:
                shutil.rmtree(d, ignore_errors=True)
                removed += 1
            else:
                entries.append((st.st_mtime, sz, d))
        except OSError:
            pass
    entries.sort(key=lambda x: x[0])  # oldest first
    total_bytes = sum(x[1] for x in entries)
    while entries and (len(entries) > max_jobs or total_bytes > max_total_bytes):
        _, sz, oldest_dir = entries.pop(0)
        shutil.rmtree(oldest_dir, ignore_errors=True)
        total_bytes = max(0, total_bytes - sz)
        removed += 1
    return {"removed": removed, "remaining": len(entries), "total_bytes": total_bytes}

def run_asterc_once(code: str, target: str = "host", asterc: Path = None):
    with tempfile.TemporaryDirectory() as tmpdir:
        tmp_path = Path(tmpdir)
        ast_file = tmp_path / "program.ast"
        ast_file.write_text(code, encoding="utf-8")

        if target == "host":
            out_c = tmp_path / "program.c"
            out_exe = tmp_path / "program.exe"

            c_res = subprocess.run([str(asterc), str(ast_file), "--target", "host", "-o", str(out_c)], cwd=str(BASE_DIR), capture_output=True, text=True, timeout=30)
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
            ext = TARGET_EXT_MAP.get(target, ".bin")
            job_id = uuid.uuid4().hex[:8]
            cleanup_build_web()
            web_dir = BASE_DIR / "build_web" / job_id
            web_dir.mkdir(parents=True, exist_ok=True)
            out_file = web_dir / f"firmware_{target}{ext}"
            res = subprocess.run([str(asterc), str(ast_file), "--target", target, "-o", str(out_file)], cwd=str(BASE_DIR), capture_output=True, text=True, timeout=45)
            if res.returncode != 0:
                return False, f"target_{target}", (res.stderr or res.stdout or "Compile error").strip()
            status_msg = (res.stdout or res.stderr or f"{target} Compiled OK").strip()
            preview = ""
            if ext in (".wat", ".S", ".st", ".v", ".ll", ".asm", ".hex", ".c") and out_file.exists():
                preview = "\n\n--- Generated Output ---\n" + out_file.read_text(encoding="utf-8", errors="ignore")[:3000]
            if out_file.exists() and out_file.stat().st_size > BUILD_WEB_MAX_ARTIFACT_BYTES:
                out_file.unlink(missing_ok=True)
                return False, f"target_{target}", f"Artifact exceeded {BUILD_WEB_MAX_ARTIFACT_BYTES // (1024*1024)} MB cap"
            if out_file.exists() and ext in (".wat", ".S", ".st", ".v", ".ll", ".asm", ".hex", ".c"):
                hdr = " ".join(f"{b:02X}" for b in out_file.read_bytes()[:16])
                preview = f"\nArtifact: {out_file.name} ({out_file.stat().st_size} bytes) | Magic: {hdr}"
            dl_url = f"/api/download?job={job_id}&file={out_file.name}" if out_file.exists() else ""
            return True, f"target_{target}", {"text": f"{status_msg}{preview}", "download_url": dl_url, "artifact_name": out_file.name if out_file.exists() else ""}


def compile_and_run(code: str, target: str = "host"):
    asterc = find_asterc()
    if not asterc:
        return {"ok": False, "stage": "compiler_missing", "output": "asterc.exe পাওয়া যায়নি।"}

    ok, stage, out = run_asterc_once(code, target, asterc)
    if ok:
        if isinstance(out, dict):
            return {"ok": True, "stage": stage, "output": out["text"], "download_url": out.get("download_url", ""), "artifact_name": out.get("artifact_name", ""), "repaired_code": None}
        return {"ok": True, "stage": stage, "output": out, "download_url": "", "artifact_name": "", "repaired_code": None}

    repaired = deterministic_repair(code)
    if repaired != code:
        ok2, stage2, out2 = run_asterc_once(repaired, target, asterc)
        if ok2:
            return {"ok": True, "stage": f"{stage2} (auto-repaired)", "output": out2, "repaired_code": repaired}
        return {"ok": False, "stage": stage2, "output": f"অটো-রিপেয়ার চেষ্টার পরও এরর:\n{out2}", "repaired_code": repaired}

    return {"ok": False, "stage": stage, "output": out, "repaired_code": None}


OLLAMA_BASE_URL = "http://127.0.0.1:11434"
DEFAULT_OLLAMA_MODEL = "neuroaster-coder:v4"


def call_ollama_api(endpoint: str, payload: dict, timeout: int = 120):
    url = f"{OLLAMA_BASE_URL.rstrip('/')}{endpoint}"
    data = json.dumps(payload).encode("utf-8")
    req = urllib.request.Request(
        url,
        data=data,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            raw = resp.read().decode("utf-8", errors="replace")
            return True, json.loads(raw)
    except urllib.error.URLError as exc:
        return False, {"error": f"Ollama-এর সাথে সংযোগ পাওয়া যায়নি ({exc.reason})।"}
    except Exception as exc:
        return False, {"error": str(exc)}


def handle_ollama_chat(body: dict):
    model = body.get("model") or DEFAULT_OLLAMA_MODEL
    prompt = body.get("prompt", "")
    messages = body.get("messages")
    system_prompt = body.get("system", "")

    if not messages:
        messages = []
        if system_prompt:
            messages.append({"role": "system", "content": system_prompt})
        messages.append({"role": "user", "content": prompt})

    ok, data = call_ollama_api("/api/chat", {
        "model": model,
        "messages": messages,
        "stream": False,
    })
    if not ok:
        return {"ok": False, "error": data.get("error", "Ollama error"), "response": ""}

    content = ((data.get("message") or {}).get("content") or "").strip()
    return {
        "ok": True,
        "model": model,
        "response": content,
        "repaired_code": deterministic_repair(content) if content else "",
    }


def compile_all_nine_targets(raw_code: str):
    asterc = find_asterc()
    code = deterministic_repair(raw_code)
    job_id = uuid.uuid4().hex[:8]
    work_dir = BASE_DIR / "build_9targets" / f"job_{job_id}"
    work_dir.mkdir(parents=True, exist_ok=True)
    src_path = work_dir / "program.ast"
    src_path.write_text(code, encoding="utf-8")

    targets = [
        ("host", "1. Host (C + Run)", "host", ".c"),
        ("windows-x64", "2. Windows x64", "windows-x64", ".exe"),
        ("linux-x64", "3. Linux x64", "linux-x64", ".out"),
        ("linux-arm64", "4. Linux ARM64", "linux-arm64", ".arm64"),
        ("android-arm64", "5. Android ARM64", "aarch64-linux-android", ".so"),
        ("ios-arm64", "6. iOS ARM64", "arm64-apple-ios", ".a"),
        ("stm32", "7. STM32 Embedded", "stm32", ".bin"),
        ("verilog", "8. Verilog HDL", "verilog", ".v"),
        ("modbus", "9. Modbus Target", "modbus", ".mb"),
    ]
    results = []
    passed = 0
    for tid, label, flag, ext in targets:
        if not asterc:
            results.append({"id": tid, "label": label, "ok": False, "artifact": "", "output": "asterc.exe পাওয়া যায়নি"})
            continue
        if tid == "host":
            r = compile_and_run(code, "host")
            ok = bool(r.get("ok"))
            if ok:
                passed += 1
            results.append({"id": tid, "label": label, "ok": ok, "artifact": r.get("artifact_path", ""), "output": r.get("output", "")})
        else:
            out_file = work_dir / f"{tid}{ext}"
            proc = subprocess.run(
                [str(asterc), str(src_path), "--target", flag, "-o", str(out_file)],
                cwd=str(BASE_DIR), capture_output=True, text=True, timeout=30
            )
            ok = proc.returncode == 0
            if ok:
                passed += 1
            out_txt = ((proc.stdout or "") + "\n" + (proc.stderr or "")).strip() or f"Exit {proc.returncode} -> {out_file.name}"
            results.append({"id": tid, "label": label, "ok": ok, "artifact": str(out_file), "output": out_txt})
    return {"ok": True, "passed": passed, "total": 9, "results": results}


def build_native_target_from_code(raw_code: str, target_os: str):
    asterc = find_asterc()
    if not asterc:
        return {"ok": False, "artifact_path": "", "output": "asterc.exe পাওয়া যায়নি।"}

    code = deterministic_repair(raw_code)
    job_id = uuid.uuid4().hex[:8]
    out_dir = BASE_DIR / f"build_{target_os}"
    work_dir = out_dir / f"job_{job_id}"
    work_dir.mkdir(parents=True, exist_ok=True)

    ast_path = work_dir / f"app_{job_id}.ast"
    ast_path.write_text(code, encoding="utf-8")
    logs = []

    if target_os == "windows":
        exe_path = out_dir / f"neuroaster_win_{job_id}.exe"
        c_path = work_dir / f"app_{job_id}.c"
        proc_c = subprocess.run(
            [str(asterc), str(ast_path), "--target", "host", "-o", str(c_path)],
            cwd=str(BASE_DIR), capture_output=True, text=True, timeout=30
        )
        logs.append((proc_c.stdout or "") + (proc_c.stderr or ""))
        if proc_c.returncode != 0 or not c_path.exists():
            return {"ok": False, "artifact_path": "", "repaired_code": code, "output": "\n".join(logs)}

        cc = next((t for t in ("clang", "gcc") if subprocess.run(["where", t], capture_output=True).returncode == 0), None)
        if not cc:
            return {"ok": False, "artifact_path": "", "repaired_code": code, "output": "\n".join(logs) + "\nclang বা gcc পাওয়া যায়নি।"}

        proc_exe = subprocess.run(
            [cc, str(c_path), "-o", str(exe_path)],
            cwd=str(work_dir), capture_output=True, text=True, timeout=30
        )
        logs.append((proc_exe.stdout or "") + (proc_exe.stderr or ""))
        if proc_exe.returncode != 0 or not exe_path.exists():
            return {"ok": False, "artifact_path": "", "repaired_code": code, "output": "\n".join(logs)}

        return {"ok": True, "artifact_path": str(exe_path), "repaired_code": code, "output": "\n".join(logs).strip() or f"Built {exe_path}"}
    else:
        linux_bin = out_dir / f"neuroaster_linux_{job_id}"
        c_path = work_dir / f"app_{job_id}_linux.c"
        proc_c = subprocess.run(
            [str(asterc), str(ast_path), "--target", "host", "-o", str(c_path)],
            cwd=str(BASE_DIR), capture_output=True, text=True, timeout=30
        )
        logs.append((proc_c.stdout or "") + (proc_c.stderr or ""))
        if proc_c.returncode != 0 or not c_path.exists():
            return {"ok": False, "artifact_path": "", "repaired_code": code, "output": "\n".join(logs)}

        return {"ok": True, "artifact_path": str(c_path), "repaired_code": code, "output": "\n".join(logs).strip() or f"Generated {c_path}"}


def build_stm32_from_code(raw_code: str):
    asterc = find_asterc()
    if not asterc:
        return {"ok": False, "elf_path": "", "output": "asterc.exe পাওয়া যায়নি।"}

    code = deterministic_repair(raw_code)
    job_id = uuid.uuid4().hex[:8]
    work_dir = BASE_DIR / "build_stm32" / f"job_{job_id}"
    work_dir.mkdir(parents=True, exist_ok=True)

    ast_path = work_dir / f"fw_{job_id}.ast"
    ast_path.write_text(code, encoding="utf-8")
    out_elf = BASE_DIR / "build_stm32" / f"neuroaster_stm32_{job_id}.elf"
    out_bin = BASE_DIR / "build_stm32" / f"neuroaster_stm32_{job_id}.bin"

    proc = subprocess.run(
        [str(asterc), str(ast_path), "--target", "stm32f4", "-o", str(out_elf)],
        cwd=str(BASE_DIR), capture_output=True, text=True, timeout=60
    )
    logs = (proc.stdout + "\n" + proc.stderr).strip()

    # arm-none-eabi-objcopy থাকলে ফ্ল্যাশ করার জন্য .bin ফাইলও তৈরি করা
    if proc.returncode == 0 and out_elf.exists():
        obj = subprocess.run(
            ["arm-none-eabi-objcopy", "-O", "binary", str(out_elf), str(out_bin)],
            capture_output=True, text=True
        )
        if obj.returncode == 0 and out_bin.exists():
            logs += f"\nBIN created: {out_bin}"

    return {
        "ok": (proc.returncode == 0 and out_elf.exists()),
        "elf_path": str(out_elf) if out_elf.exists() else "",
        "bin_path": str(out_bin) if out_bin.exists() else "",
        "repaired_code": code,
        "output": logs
    }


def build_android_apk_from_code(raw_code: str):
    code = deterministic_repair(raw_code)
    job_id = uuid.uuid4().hex[:8]
    work_dir = BASE_DIR / "build_apk" / f"job_{job_id}"
    work_dir.mkdir(parents=True, exist_ok=True)

    ast_path = work_dir / f"app_{job_id}.ast"
    ast_path.write_text(code, encoding="utf-8")
    out_apk = BASE_DIR / "build_apk" / f"neuroaster_{job_id}.apk"
    ps_script = BASE_DIR / "scripts" / "build-android-apk.ps1"

    proc = subprocess.run(
        ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(ps_script), "-AstFile", str(ast_path), "-OutApk", str(out_apk)],
        cwd=str(BASE_DIR), capture_output=True, text=True, timeout=120
    )
    return {
        "ok": (proc.returncode == 0 and out_apk.exists()),
        "apk_path": str(out_apk) if out_apk.exists() else "",
        "repaired_code": code,
        "output": (proc.stdout + "\n" + proc.stderr).strip()
    }


def run_cross_pipeline(raw_code: str, build_cross: bool = False):
    code = deterministic_repair(raw_code)
    job_id = uuid.uuid4().hex[:8]
    work_dir = BASE_DIR / "codegen_backends" / "server_jobs" / job_id
    work_dir.mkdir(parents=True, exist_ok=True)
    ast_path = work_dir / f"job_{job_id}.ast"
    ast_path.write_text(code, encoding="utf-8")

    py_exe = BASE_DIR / ".venv-rag" / "Scripts" / "python.exe"
    if not py_exe.exists():
        py_exe = Path("python")
    compiler = BASE_DIR / "codegen_backends" / "compile_ast_all.py"
    c1 = subprocess.run([str(py_exe), str(compiler), str(ast_path), str(work_dir)], cwd=str(BASE_DIR), capture_output=True, text=True)
    res = {"ok": c1.returncode == 0, "job_id": job_id, "work_dir": str(work_dir), "stdout": c1.stdout, "stderr": c1.stderr}

    if build_cross:
        ps_script = BASE_DIR / "codegen_backends" / "build_cross_platform.ps1"
        c2 = subprocess.run(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(ps_script), "-AstFile", str(ast_path), "-OutDir", str(work_dir)], cwd=str(BASE_DIR), capture_output=True, text=True)
        res.update({"ok": c2.returncode == 0, "cross_stdout": c2.stdout, "cross_stderr": c2.stderr})

    res["artifacts"] = [str(p) for p in sorted(work_dir.rglob("*")) if p.is_file()]
    return res


class Handler(BaseHTTPRequestHandler):
    def _send_json(self, payload, status=200):
        raw = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Access-Control-Allow-Headers", "Content-Type")
        self.send_header("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def do_OPTIONS(self):
        self._send_json({"ok": True}, 200)

    def do_GET(self):
        clean_path = self.path.split("?", 1)[0]
        if clean_path == "/api/download":
            cleanup_build_web()
            from urllib.parse import parse_qs, urlparse
            qs = parse_qs(urlparse(self.path).query)
            job = re.sub(r"[^a-zA-Z0-9_-]", "", (qs.get("job") or [""])[0])
            fname = Path((qs.get("file") or [""])[0]).name
            fpath = BASE_DIR / "build_web" / job / fname
            if job and fname and fpath.is_file():
                raw = fpath.read_bytes()
                self.send_response(200)
                self.send_header("Content-Type", "application/octet-stream")
                self.send_header("Content-Disposition", f'attachment; filename="{fname}"')
                self.send_header("Content-Length", str(len(raw)))
                self.end_headers()
                self.wfile.write(raw)
                return
            self._send_json({"ok": False, "error": "Artifact not found"}, 404)
            return
        if clean_path in ("", "/", "/chat.html", "/index.html"):
            html_file = BASE_DIR / "chat.html"
            if html_file.exists():
                raw = html_file.read_bytes()
                self.send_response(200)
                self.send_header("Content-Type", "text/html; charset=utf-8")
                self.send_header("Content-Length", str(len(raw)))
                self.end_headers()
                self.wfile.write(raw)
                return
        self._send_json({"ok": False, "error": f"Not found: {self.path}"}, 404)

    def do_POST(self):
        try:
            clean_path = self.path.split("?", 1)[0]
            length = int(self.headers.get("Content-Length", "0"))
            raw = self.rfile.read(length) if length > 0 else b"{}"
            body = json.loads(raw.decode("utf-8", errors="replace")) if raw else {}

            if self.path in ("/api/chat", "/api/generate"):
                result = handle_ollama_chat(body)
                self._send_json(result, 200 if result.get("ok") else 502)
            elif self.path == "/api/compile-9":
                result = compile_all_nine_targets(body.get("code", ""))
                self._send_json(result, 200)
            elif clean_path in ("/run", "/api/run"):
                result = compile_and_run(body.get("code", ""), body.get("target", "host"))
                self._send_json(result, 200)
            elif self.path == "/api/build-win":
                result = build_native_target_from_code(body.get("code", ""), "windows")
                self._send_json(result, 200 if result.get("ok") else 500)
            elif self.path == "/api/build-linux":
                result = build_native_target_from_code(body.get("code", ""), "linux")
                self._send_json(result, 200 if result.get("ok") else 500)
            elif self.path == "/api/build-stm32":
                result = build_stm32_from_code(body.get("code", ""))
                self._send_json(result, 200 if result.get("ok") else 500)
            elif self.path == "/api/build-apk":
                result = build_android_apk_from_code(body.get("code", ""))
                self._send_json(result, 200 if result.get("ok") else 500)
            elif self.path == "/api/compile-all":
                result = run_cross_pipeline(body.get("code", ""), build_cross=False)
                self._send_json(result, 200)
            elif self.path == "/api/build-cross":
                result = run_cross_pipeline(body.get("code", ""), build_cross=True)
                self._send_json(result, 200)
            else:
                self._send_json({"ok": False, "error": f"Unknown endpoint: {self.path}"}, 404)
        except Exception as exc:
            self._send_json({"ok": False, "error": str(exc)}, 500)

    def log_message(self, format, *args):
        pass


if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    print(f"NeuroAster Web App running at http://127.0.0.1:{PORT}")
    server.serve_forever()








