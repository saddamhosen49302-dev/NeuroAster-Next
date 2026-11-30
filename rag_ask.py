import chromadb, ollama, sys, subprocess, tempfile
from pathlib import Path

client = chromadb.PersistentClient(path="./neuroaster_db")
col = client.get_collection("neuroaster_examples")

MODEL = "neuroaster-coder"

def clean_code(text: str) -> str:
    text = text.strip()
    if "```" in text:
        parts = text.split("```")
        if len(parts) >= 3:
            code_block = parts[1]
            if "\n" in code_block:
                first_line, rest = code_block.split("\n", 1)
                if first_line.strip().isalpha():
                    code_block = rest
            return code_block.strip()
    return text

def verify_with_asterc(code: str):
    asterc = next((b for b in [Path("target/release/asterc.exe"), Path("target/debug/asterc.exe")] if b.exists()), None)
    if not asterc:
        return None, "asterc.exe not found"
    with tempfile.NamedTemporaryFile(suffix=".ast", delete=False, mode="w", encoding="utf-8") as tmp:
        tmp.write(code)
        tmp_path = Path(tmp.name)
    out_c = tmp_path.with_suffix(".c")
    try:
        res = subprocess.run([str(asterc), str(tmp_path), "--target", "host", "-o", str(out_c)],
                             capture_output=True, text=True)
        return (res.returncode == 0), (res.stderr or res.stdout).strip()
    finally:
        tmp_path.unlink(missing_ok=True)
        out_c.unlink(missing_ok=True)

def ask(q: str, n: int = 2):
    res = col.query(query_texts=[q], n_results=n)
    examples = ""
    for i, doc in enumerate(res["documents"][0]):
        examples += f"\n--- {res['metadatas'][0][i]['name']} ---\n{doc[:1000]}\n"

    prompt = (
        f"Reference NeuroAster examples:\n{examples}\n\n"
        f"Task: {q}\n"
        "Write ONLY valid NeuroAster code using `while` loops (NO `for`). Function parameters are immutable—use `let mut` local variables. No prose, no markdown fences."
    )
    r = ollama.generate(model=MODEL, prompt=prompt, options={"temperature": 0.1, "num_predict": 250})
    code = clean_code(r["response"])

    ok, msg = verify_with_asterc(code)
    attempts = 0
    while ok is False and msg and attempts < 2:
        attempts += 1
        fix_prompt = (
            f"Fix this NeuroAster compile error:\n{msg}\n\nCode:\n{code}\n\n"
            "Output ONLY fixed NeuroAster code. Remember: NO `for` loops (use `while`), function params are immutable (copy to `let mut`)."
        )
        r_fix = ollama.generate(model=MODEL, prompt=fix_prompt, options={"temperature": 0.1, "num_predict": 250})
        code = clean_code(r_fix["response"])
        ok, msg = verify_with_asterc(code)

    status = "[COMPILED OK]" if ok is True else (f"[COMPILE ERROR: {msg}]" if ok is False else "[UNVERIFIED]")
    return f"{code}\n\n// {status}"

if __name__ == "__main__":
    if len(sys.argv) > 1:
        print(ask(" ".join(sys.argv[1:])))
    else:
        print("NeuroAster Local Coder Ready! (Type 'exit' to quit)")
        while True:
            q = input("\n> ").strip()
            if q.lower() in ("exit", "quit"):
                break
            if q:
                print("\n" + ask(q))
