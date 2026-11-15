import chromadb, ollama, sys

client = chromadb.PersistentClient(path="./neuroaster_db")
col = client.get_collection("neuroaster_examples")

MODEL = "qwen2.5-coder:3b"

SYSTEM = """You are a NeuroAster coding assistant. NeuroAster is a Rust-like language with 7 backends (host/wasm/avr/plc-st/verilog/llvm/bare).

Key facts:
- fn, struct, enum, while, if, match - same as Rust
- let (a, b) = arr; is array destructure (compiles to a=arr[0])
- Tuple literals (1,2) NOT supported - use arrays [1,2]
- Generics need type annotation: let p: Pair<int> = Pair {a:1, b:2}
- FFI: extern "C" { fn puts(s: string) -> int; }
- NO for-loops (use while), NO format!, NO string methods
- print_int(x) for output

Use the REAL NeuroAster examples below as reference. Match their style."""

def ask(q, n=5):
    res = col.query(query_texts=[q], n_results=n)  # auto-embed query
    examples = ""
    for i, doc in enumerate(res["documents"][0]):
        examples += f"\n--- {res['metadatas'][0][i]['name']} ---\n{doc}\n"
    prompt = f"{SYSTEM}\n\nEXAMPLES:{examples}\n\nRequest: {q}\n\nOutput ONLY NeuroAster code inside ```neuroaster fences. NO prose, NO explanations, NO markdown outside the fence. Start with ```neuroaster, end with ```. Nothing before or after."
    r = ollama.generate(model=MODEL, prompt=prompt, options={"temperature": 0.2, "num_predict": 400})
    return r["response"]

if len(sys.argv) > 1:
    print(ask(" ".join(sys.argv[1:])))
else:
    while True:
        q = input("\n> ").strip()
        if q.lower() in ("exit","quit"): break
        if q: print(ask(q))

