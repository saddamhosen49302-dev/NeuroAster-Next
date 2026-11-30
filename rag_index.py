import chromadb
from pathlib import Path
import shutil

if Path("./neuroaster_db").exists():
    shutil.rmtree("./neuroaster_db")

client = chromadb.PersistentClient(path="./neuroaster_db")
col = client.create_collection("neuroaster_examples")

skip_tokens = ("fail", "should_fail", "unsupported", "probe")
files = []
for pattern in ["examples/**/*.ast", "smoke_tests/*.ast", "benchmarks/**/*.ast", "feature_tests/**/*.ast", "stdlib/*.ast"]:
    for f in Path(".").glob(pattern):
        name_low = f.name.lower()
        if any(tok in name_low for tok in skip_tokens):
            continue
        files.append(f)

docs, metas, ids = [], [], []

# Language reference-ও যোগ করা হলো
ref = Path("docs/language-reference.md")
if ref.exists():
    docs.append(ref.read_text(encoding="utf-8", errors="ignore"))
    metas.append({"file": str(ref), "name": "language_reference"})
    ids.append("doc_ref")

for i, f in enumerate(files):
    try:
        code = f.read_text(encoding="utf-8", errors="ignore").strip()
        if len(code) < 15:
            continue
        if len(code) > 5000:
            code = code[:5000]
        docs.append(code)
        metas.append({"file": str(f), "name": f.stem})
        ids.append(f"doc_{i}")
    except Exception:
        pass

print(f"Indexing {len(docs)} clean NeuroAster files...")
col.add(documents=docs, metadatas=metas, ids=ids)
print(f"DONE: {col.count()} examples indexed into neuroaster_db!")
