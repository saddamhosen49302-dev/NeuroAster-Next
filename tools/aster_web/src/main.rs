use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const HTML_PAGE: &str = r#"<!DOCTYPE html>
<html lang="bn">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>NeuroAster Playground - Bangla AI &amp; ONNX Inference</title>
<style>
  :root { --bg: #0f172a; --panel: #1e293b; --accent: #38bdf8; --green: #22c55e; --text: #f1f5f9; --border: #334155; }
  * { box-sizing: border-box; font-family: 'Segoe UI', system-ui, sans-serif; }
  body { margin: 0; background: var(--bg); color: var(--text); display: flex; flex-direction: column; height: 100vh; }
  header { padding: 12px 20px; background: var(--panel); border-bottom: 1px solid var(--border); display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; }
  header h1 { margin: 0; font-size: 1.15rem; color: var(--accent); }
  .controls { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  select, button, .file-label { padding: 8px 14px; border-radius: 6px; border: 1px solid var(--border); background: #0f172a; color: var(--text); font-size: 0.9rem; cursor: pointer; }
  .file-label { border-color: #38bdf8; color: #7dd3fc; display: inline-flex; align-items: center; gap: 6px; }
  .file-label input { display: none; }
  button.run { background: var(--green); color: #052e16; font-weight: 700; border: none; }
  button.run:hover { filter: brightness(1.1); }
  main { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; padding: 12px; flex: 1; overflow: hidden; }
  @media (max-width: 850px) { main { grid-template-columns: 1fr; overflow-y: auto; } }
  .card { background: var(--panel); border: 1px solid var(--border); border-radius: 8px; display: flex; flex-direction: column; overflow: hidden; }
  .card-header { padding: 8px 14px; background: rgba(15,23,42,0.6); border-bottom: 1px solid var(--border); font-size: 0.85rem; font-weight: 600; color: #94a3b8; display: flex; justify-content: space-between; align-items: center; }
  textarea { flex: 1; width: 100%; background: #0b1120; color: #e2e8f0; border: none; padding: 14px; font-family: 'Consolas', 'Fira Code', monospace; font-size: 14px; line-height: 1.5; resize: none; outline: none; }
  pre { margin: 0; padding: 14px; overflow: auto; font-family: 'Consolas', monospace; font-size: 13px; line-height: 1.45; white-space: pre-wrap; word-break: break-word; }
  .out-box { flex: 1; display: flex; flex-direction: column; overflow: hidden; }
  .console { height: 42%; border-bottom: 1px solid var(--border); overflow: auto; background: #020617; color: #4ade80; }
  .code-out { flex: 1; overflow: auto; background: #0b1120; color: #cbd5e1; }
  .badge { background: #1e3a8a; color: #93c5fd; padding: 2px 8px; border-radius: 99px; font-size: 0.75rem; }
  .onnx-tag { color: #fbbf24; font-size: 0.8rem; }
</style>
</head>
<body>
<header>
  <h1>NeuroAster Web Playground <span class="badge">Bangla + Real ONNX + Verilog</span></h1>
  <div class="controls">
    <select id="preset" onchange="loadPreset()">
      <option value="bangla_ai">&#x09AC;&#x09BE;&#x0982;&#x09B2;&#x09BE; AI &#x09AA;&#x09BE;&#x0987;&#x09AA;&#x09B2;&#x09BE;&#x0987;&#x09A8; (Tensor + NN + SNN + ONNX)</option>
      <option value="snn_hw">&#x09B8;&#x09CD;&#x09AA;&#x09BE;&#x0987;&#x0995;&#x09BF;&#x0982; &#x09A8;&#x09BF;&#x0989;&#x09B0;&#x09BE;&#x09B2; &#x09A8;&#x09C7;&#x099F;&#x0993;&#x09DF;&#x09BE;&#x09B0;&#x09CD;&#x0995; (SNN LIF)</option>
      <option value="english_ai">English AI Inference Demo</option>
    </select>
    <label class="file-label" title="Upload custom .onnx model">
      &#x1F4C2; <span id="onnxFileName">Upload .onnx</span>
      <input type="file" id="onnxInput" accept=".onnx" onchange="handleOnnxFile(event)">
    </label>
    <select id="target">
      <option value="run">Compile &amp; Run Native AI</option>
      <option value="c">Emit C99 Code</option>
      <option value="verilog">Emit Verilog RTL</option>
    </select>
    <button class="run" onclick="runCode()">&#x25B6; &#x099A;&#x09BE;&#x09B2;&#x09BE;&#x09A8; (Run)</button>
  </div>
</header>
<main>
  <div class="card">
    <div class="card-header">
      <span>Source Code (.ast)</span>
      <span id="onnxBadge" class="onnx-tag">Model: Built-in / Default</span>
    </div>
    <textarea id="editor" spellcheck="false"></textarea>
  </div>
  <div class="card out-box">
    <div class="card-header"><span>Console &amp; Execution Output</span><span id="exitCode">Exit: -</span></div>
    <pre class="console" id="consoleOut">Click Run to compile and execute...</pre>
    <div class="card-header"><span>Generated Code (C99 / Verilog RTL / Compiler Log)</span></div>
    <pre class="code-out" id="generatedOut"></pre>
  </div>
</main>
<script>
let uploadedOnnxBase64 = "";
let uploadedOnnxName = "";

const PRESETS = {
  bangla_ai: `\u09ab\u09be\u0982\u09b6\u09a8 \u09ae\u09c2\u09b2() -> int {
    \u09b8\u0982\u09b0\u0995\u09cd\u09b7\u09a3 \u0987\u09a8\u09aa\u09c1\u099f: Tensor<f32, [1, 16]> = Tensor::ones();
    \u09b8\u0982\u09b0\u0995\u09cd\u09b7\u09a3 \u09a8\u09c7\u099f = nn::Sequential([
        nn::Linear(16, 10),
        nn::ReLU()
    ]);
    \u09b8\u0982\u09b0\u0995\u09cd\u09b7\u09a3 \u0986\u0989\u099f = \u09a8\u09c7\u099f.forward(\u0987\u09a8\u09aa\u09c1\u099f);

    \u09b8\u0982\u09b0\u0995\u09cd\u09b7\u09a3 \u09b8\u09cd\u09aa\u09be\u0987\u0995_\u0995\u09cb\u09b0 = snn::LIFLayer(16, 0.5);
    \u09b8\u0982\u09b0\u0995\u09cd\u09b7\u09a3 \u09b8\u09cd\u09aa\u09be\u0987\u0995_\u0986\u0989\u099f = \u09b8\u09cd\u09aa\u09be\u0987\u0995_\u0995\u09cb\u09b0.step(\u0986\u0989\u099f);

    \u09b8\u0982\u09b0\u0995\u09cd\u09b7\u09a3 \u09ae\u09a1\u09c7\u09b2 = onnx::load("model.onnx");
    \u09b8\u0982\u09b0\u0995\u09cd\u09b7\u09a3 \u09aa\u09cd\u09b0\u09c7\u09a1\u09bf\u0995\u09b6\u09a8: int = \u09ae\u09a1\u09c7\u09b2.run(\u09b8\u09cd\u09aa\u09be\u0987\u0995_\u0986\u0989\u099f).argmax();

    \u09a6\u09c7\u0996\u09be\u0993("Bangla AI Pipeline Executed Successfully!");
    \u09ab\u09c7\u09b0\u09a4 \u09aa\u09cd\u09b0\u09c7\u09a1\u09bf\u0995\u09b6\u09a8;
}`,
  snn_hw: `\u09ab\u09be\u0982\u09b6\u09a8 \u09ae\u09c2\u09b2() -> int {
    \u09b8\u0982\u09b0\u0995\u09cd\u09b7\u09a3 \u0987\u09a8\u09aa\u09c1\u099f: Tensor<f32, [1, 16]> = Tensor::zeros();
    \u09b8\u0982\u09b0\u0995\u09cd\u09b7\u09a3 \u09a8\u09bf\u0989\u09b0\u09a8 = snn::LIFLayer(16, 0.4);
    \u09b8\u0982\u09b0\u0995\u09cd\u09b7\u09a3 \u09b8\u09cd\u09aa\u09be\u0987\u0995 = \u09a8\u09bf\u0989\u09b0\u09a8.step(\u0987\u09a8\u09aa\u09c1\u099f);
    \u09b8\u0982\u09b0\u0995\u09cd\u09b7\u09a3 \u0995\u09cd\u09b2\u09be\u09b8: int = \u09b8\u09cd\u09aa\u09be\u0987\u0995.argmax();
    \u09a6\u09c7\u0996\u09be\u0993("SNN Neuromorphic Step Complete!");
    \u09ab\u09c7\u09b0\u09a4 \u0995\u09cd\u09b2\u09be\u09b8;
}`,
  english_ai: `fn main() -> int {
    let x: Tensor<f32, [1, 16]> = Tensor::ones();
    let layer = nn::Linear(16, 10);
    let out = layer.forward(x);
    let model = onnx::load("model.onnx");
    let pred: int = model.run(out).argmax();
    println("English AI Pipeline Executed!");
    return pred;
}`
};

function handleOnnxFile(event) {
  const file = event.target.files[0];
  if (!file) return;
  uploadedOnnxName = file.name;
  document.getElementById('onnxFileName').textContent = file.name;
  document.getElementById('onnxBadge').textContent = 'Model: ' + file.name + ' (' + file.size + ' B)';

  const reader = new FileReader();
  reader.onload = function(e) {
    const bytes = new Uint8Array(e.target.result);
    let binary = '';
    const chunk = 0x8000;
    for (let i = 0; i < bytes.length; i += chunk) {
      binary += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
    }
    uploadedOnnxBase64 = btoa(binary);

    const editor = document.getElementById('editor');
    editor.value = editor.value.replace(/onnx::load\("[^"]*"\)/g, 'onnx::load("' + file.name + '")');
  };
  reader.readAsArrayBuffer(file);
}

function loadPreset() {
  const key = document.getElementById('preset').value;
  let code = PRESETS[key];
  if (uploadedOnnxName) {
    code = code.replace(/onnx::load\("[^"]*"\)/g, 'onnx::load("' + uploadedOnnxName + '")');
  }
  document.getElementById('editor').value = code;
}

async function runCode() {
  const code = document.getElementById('editor').value;
  const target = document.getElementById('target').value;
  document.getElementById('consoleOut').textContent = 'Compiling & running with ' + (uploadedOnnxName || 'default model') + '...';

  const payload = uploadedOnnxBase64
    ? uploadedOnnxBase64 + "\n---ASTER_SOURCE---\n" + code
    : code;

  try {
    const res = await fetch('/api/compile', {
      method: 'POST',
      headers: {
        'Content-Type': 'text/plain; charset=utf-8',
        'X-Target': target,
        'X-Has-Onnx': uploadedOnnxBase64 ? '1' : '0'
      },
      body: payload
    });
    const data = await res.json();
    document.getElementById('consoleOut').textContent = data.stdout || '(No console output)';
    document.getElementById('generatedOut').textContent = data.generated || data.stderr || '';
    document.getElementById('exitCode').textContent = 'Exit / Argmax: ' + data.exit_code;
  } catch (err) {
    document.getElementById('consoleOut').textContent = String(err);
  }
}

loadPreset();
</script>
</body>
</html>
"#;

fn decode_base64(input: &str) -> Vec<u8> {
    let mut table = [255u8; 256];
    for (i, &b) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".iter().enumerate() {
        table[b as usize] = i as u8;
    }
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for &b in input.as_bytes() {
        if b == b'=' || b == b'\r' || b == b'\n' || b == b' ' {
            continue;
        }
        let val = table[b as usize];
        if val == 255 {
            continue;
        }
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    out
}

fn rewrite_onnx_load_path(source: &str, real_path: &str) -> String {
    let needle = "onnx::load(\"";
    let mut result = String::with_capacity(source.len() + 64);
    let mut rest = source;
    while let Some(idx) = rest.find(needle) {
        result.push_str(&rest[..idx + needle.len()]);
        let after_quote = &rest[idx + needle.len()..];
        if let Some(end_q) = after_quote.find('"') {
            result.push_str(real_path);
            result.push('"');
            rest = &after_quote[end_q + 1..];
        } else {
            rest = after_quote;
            break;
        }
    }
    result.push_str(rest);
    result
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn find_asterc() -> PathBuf {
    let release = PathBuf::from(r"target\release\asterc.exe");
    if release.exists() {
        return release;
    }
    PathBuf::from("asterc")
}

fn execute_pipeline(raw_body: &str, target: &str, has_onnx: bool) -> String {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let tmp = std::env::temp_dir();
    let ast_path = tmp.join(format!("aster_web_{}.ast", stamp));
    let c_path = tmp.join(format!("aster_web_{}.c", stamp));
    let v_path = tmp.join(format!("aster_web_{}.v", stamp));
    let exe_path = tmp.join(format!("aster_web_{}.exe", stamp));
    let onnx_path = tmp.join(format!("aster_web_{}.onnx", stamp));

    let mut source_code = raw_body.to_string();
    let mut saved_onnx = false;

    if has_onnx {
        if let Some((b64_part, code_part)) = raw_body.split_once("\n---ASTER_SOURCE---\n") {
            let onnx_bytes = decode_base64(b64_part);
            if !onnx_bytes.is_empty() && fs::write(&onnx_path, &onnx_bytes).is_ok() {
                saved_onnx = true;
                let escaped_onnx = onnx_path.to_string_lossy().replace('\\', "/");
                source_code = rewrite_onnx_load_path(code_part, &escaped_onnx);
            } else {
                source_code = code_part.to_string();
            }
        }
    }

    let cleanup = |has_model: bool| {
        let _ = fs::remove_file(&ast_path);
        let _ = fs::remove_file(&c_path);
        let _ = fs::remove_file(&v_path);
        let _ = fs::remove_file(&exe_path);
        if has_model {
            let _ = fs::remove_file(&onnx_path);
        }
    };

    if let Err(e) = fs::write(&ast_path, source_code.as_bytes()) {
        cleanup(saved_onnx);
        return format!(r#"{{"success":false,"exit_code":-1,"stdout":"","stderr":"Failed to write temp file: {}","generated":""}}"#, json_escape(&e.to_string()));
    }

    let asterc = find_asterc();

    if target == "verilog" {
        let out = Command::new(&asterc)
            .arg(&ast_path)
            .arg("--target")
            .arg("verilog")
            .arg("-o")
            .arg(&v_path)
            .output();
        return match out {
            Ok(o) => {
                let verilog = fs::read_to_string(&v_path).unwrap_or_default();
                let stderr = String::from_utf8_lossy(&o.stderr).to_string();
                let success = o.status.success() && !verilog.is_empty();
                cleanup(saved_onnx);
                format!(
                    r#"{{"success":{},"exit_code":{},"stdout":"{}","stderr":"{}","generated":"{}"}}"#,
                    success,
                    o.status.code().unwrap_or(1),
                    json_escape(if success { "Verilog RTL generated successfully!" } else { "Verilog emission failed." }),
                    json_escape(&stderr),
                    json_escape(&verilog)
                )
            }
            Err(e) => {
                cleanup(saved_onnx);
                format!(r#"{{"success":false,"exit_code":-1,"stdout":"","stderr":"{}","generated":""}}"#, json_escape(&e.to_string()))
            }
        };
    }

    let emit_out = Command::new(&asterc)
        .arg(&ast_path)
        .arg("--emit")
        .arg("c")
        .arg("-o")
        .arg(&c_path)
        .output();

    let (emit_ok, emit_stderr) = match emit_out {
        Ok(o) => (o.status.success(), String::from_utf8_lossy(&o.stderr).to_string()),
        Err(e) => {
            cleanup(saved_onnx);
            return format!(r#"{{"success":false,"exit_code":-1,"stdout":"","stderr":"{}","generated":""}}"#, json_escape(&e.to_string()));
        }
    };

    let mut c_code = fs::read_to_string(&c_path).unwrap_or_default();
    if !emit_ok || c_code.is_empty() {
        cleanup(saved_onnx);
        return format!(
            r#"{{"success":false,"exit_code":1,"stdout":"Compilation Error","stderr":"{}","generated":"{}"}}"#,
            json_escape(&emit_stderr),
            json_escape(&emit_stderr)
        );
    }

    if !c_code.contains("int main(") {
        c_code.push_str("\nint main(void) { return \\u09ae\\u09c2\\u09b2(); }\n");
        let _ = fs::write(&c_path, c_code.as_bytes());
    }

    if target == "c" {
        cleanup(saved_onnx);
        return format!(
            r#"{{"success":true,"exit_code":0,"stdout":"C99 code generated successfully!","stderr":"","generated":"{}"}}"#,
            json_escape(&c_code)
        );
    }

    let cc_res = Command::new("gcc")
        .arg("-O2")
        .arg(&c_path)
        .arg("-o")
        .arg(&exe_path)
        .arg("-lm")
        .output()
        .or_else(|_| {
            Command::new("clang")
                .arg("-O2")
                .arg(&c_path)
                .arg("-o")
                .arg(&exe_path)
                .output()
        });

    match cc_res {
        Ok(cc) if cc.status.success() => {
            let run_res = Command::new(&exe_path).output();
            cleanup(saved_onnx);
            match run_res {
                Ok(r) => {
                    let stdout = String::from_utf8_lossy(&r.stdout).to_string();
                    let stderr = String::from_utf8_lossy(&r.stderr).to_string();
                    let code = r.status.code().unwrap_or(0);
                    let info_prefix = if saved_onnx {
                        "[Custom .onnx Weights Loaded & Executed]\n"
                    } else {
                        ""
                    };
                    format!(
                        r#"{{"success":true,"exit_code":{},"stdout":"{}{}","stderr":"{}","generated":"{}"}}"#,
                        code,
                        json_escape(info_prefix),
                        json_escape(&stdout),
                        json_escape(&stderr),
                        json_escape(&c_code)
                    )
                }
                Err(e) => format!(r#"{{"success":false,"exit_code":-1,"stdout":"","stderr":"{}","generated":""}}"#, json_escape(&e.to_string())),
            }
        }
        Ok(cc) => {
            cleanup(saved_onnx);
            let err = String::from_utf8_lossy(&cc.stderr).to_string();
            format!(
                r#"{{"success":false,"exit_code":1,"stdout":"C Compiler Error","stderr":"{}","generated":"{}"}}"#,
                json_escape(&err),
                json_escape(&c_code)
            )
        }
        Err(e) => {
            cleanup(saved_onnx);
            format!(r#"{{"success":false,"exit_code":-1,"stdout":"","stderr":"GCC/Clang not found: {}","generated":""}}"#, json_escape(&e.to_string()))
        }
    }
}

fn handle_client(mut stream: TcpStream) {
    let mut buf = vec![0u8; 65536];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };

    let header_end = buf[..n]
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| i + 4)
        .unwrap_or(n);
    let headers_str = String::from_utf8_lossy(&buf[..header_end]);
    let mut lines = headers_str.lines();
    let first_line = lines.next().unwrap_or("");

    let mut target = "run".to_string();
    let mut has_onnx = false;
    let mut content_length: usize = 0;

    for line in lines {
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("X-Target") {
                target = v.trim().to_string();
            } else if k.eq_ignore_ascii_case("X-Has-Onnx") {
                has_onnx = v.trim() == "1";
            } else if k.eq_ignore_ascii_case("Content-Length") {
                content_length = v.trim().parse().unwrap_or(0);
            }
        }
    }

    if first_line.starts_with("POST /api/compile") {
        let mut body_bytes = buf[header_end..n].to_vec();
        while body_bytes.len() < content_length {
            let mut extra = vec![0u8; (content_length - body_bytes.len()).min(65536)];
            match stream.read(&mut extra) {
                Ok(0) | Err(_) => break,
                Ok(m) => body_bytes.extend_from_slice(&extra[..m]),
            }
        }
        let body_str = String::from_utf8_lossy(&body_bytes);
        let json = execute_pipeline(&body_str, &target, has_onnx);
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            json.len(),
            json
        );
        let _ = stream.write_all(resp.as_bytes());
    } else {
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            HTML_PAGE.len(),
            HTML_PAGE
        );
        let _ = stream.write_all(resp.as_bytes());
    }
}

fn main() {
    let addr = "127.0.0.1:8080";
    let listener = TcpListener::bind(addr).expect("Failed to bind 127.0.0.1:8080");
    println!("NeuroAster Web Playground (with Custom .onnx Upload) running at http://{}", addr);
    for stream in listener.incoming().flatten() {
        handle_client(stream);
    }
}