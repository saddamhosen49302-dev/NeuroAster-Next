import chromadb
from pathlib import Path
import shutil

if Path("./neuroaster_db").exists():
    shutil.rmtree("./neuroaster_db")

# ChromaDB built-in embedder (ONNX, ~80 MB first-time download, ~3 sec startup)
client = chromadb.PersistentClient(path="./neuroaster_db")
col = client.create_collection("neuroaster_examples")

files = []
for pattern in ["examples/**/*.ast", "smoke_tests/*.ast", "benchmarks/**/*.ast", "feature_tests/**/*.ast"]:
    files.extend(Path(".").glob(pattern))

print(f"Found {len(files)} .ast files")

docs, metas, ids = [], [], []
for i, f in enumerate(files):
    try:
        code = f.read_text(encoding="utf-8", errors="ignore")
        if len(code.strip()) < 15: continue
        if len(code) > 5000: code = code[:5000]
        docs.append(code)
        metas.append({"file": str(f), "name": f.stem})
        ids.append(f"doc_{i}")
    except: pass

print(f"Encoding {len(docs)} examples with ONNX embedder (no transformers)...")
col.add(documents=docs, metadatas=metas, ids=ids)  # auto-embed
print(f"DONE: {col.count()} examples indexed")
