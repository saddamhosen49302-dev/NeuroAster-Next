from pathlib import Path
import re

p = Path("packages/registry.json")
text = p.read_text(encoding="utf-8")
new_text, n = re.subn(r'"version"\s*:\s*"0\.1\.0-alpha"', '"version":"0.1.0-alpha60"', text, count=1)
if n == 0:
    raise SystemExit("Target version string not found")
p.write_text(new_text, encoding="utf-8")
print("Updated registry.json -> 0.1.0-alpha60")
