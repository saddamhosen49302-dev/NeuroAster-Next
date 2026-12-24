use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryIndexEntry {
    pub id: u32,
    pub name: String,
    pub version: String,
    pub category: String,
    pub rel_path: String,
    pub backend_mask: u8,
    pub primitives: Vec<String>,
    pub est_flash_bytes: u32,
    pub est_lut_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryStats {
    pub total_libraries: usize,
    pub avr_count: usize,
    pub plc_count: usize,
    pub wasm_count: usize,
    pub llvm_count: usize,
    pub verilog_count: usize,
    pub elapsed_ms: u128,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryIndex {
    pub schema_version: u32,
    pub stats: RegistryStats,
    pub entries: Vec<LibraryIndexEntry>,
}

#[derive(Serialize)]
struct SearchResponse<'a> {
    total_index: usize,
    matched_count: usize,
    returned_count: usize,
    backend_filter: String,
    query: String,
    results: Vec<&'a LibraryIndexEntry>,
}

fn backend_flag_from_name(name: &str) -> Option<u8> {
    match name.trim().to_ascii_lowercase().as_str() {
        "avr" => Some(1 << 0),
        "plc" | "plc_st" => Some(1 << 1),
        "wasm" => Some(1 << 2),
        "llvm" => Some(1 << 3),
        "verilog" | "hdl" => Some(1 << 4),
        _ => None,
    }
}

fn url_decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(' ');
            i += 1;
        } else if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = &s[i + 1..i + 3];
            if let Ok(val) = u8::from_str_radix(hex, 16) {
                out.push(val as char);
                i += 3;
                continue;
            }
            out.push(bytes[i] as char);
            i += 1;
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

fn parse_query_params(target: &str) -> (String, String, usize) {
    let mut q = String::new();
    let mut backend = String::new();
    let mut limit: usize = 50;

    if let Some((_, query_str)) = target.split_once('?') {
        for pair in query_str.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                let decoded_v = url_decode(v);
                match k {
                    "q" => q = decoded_v,
                    "backend" => backend = decoded_v,
                    "limit" => {
                        if let Ok(n) = decoded_v.trim().parse::<usize>() {
                            limit = n.clamp(1, 5000);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    (q, backend, limit)
}

fn run_search<'a>(
    index: &'a RegistryIndex,
    query: &str,
    backend_str: &str,
    limit: usize,
) -> SearchResponse<'a> {
    let q_lower = query.trim().to_ascii_lowercase();
    let flag_opt = if backend_str.trim().is_empty() || backend_str.eq_ignore_ascii_case("all") {
        None
    } else {
        backend_flag_from_name(backend_str)
    };

    let filtered: Vec<&'a LibraryIndexEntry> = index
        .entries
        .iter()
        .filter(|e| {
            if let Some(mask) = flag_opt {
                if (e.backend_mask & mask) == 0 {
                    return false;
                }
            }
            if q_lower.is_empty() {
                return true;
            }
            e.name.to_ascii_lowercase().contains(&q_lower)
                || e.category.to_ascii_lowercase().contains(&q_lower)
                || e.primitives.iter().any(|p| p.to_ascii_lowercase().contains(&q_lower))
        })
        .collect();

    let matched_count = filtered.len();
    let results: Vec<&'a LibraryIndexEntry> = filtered.into_iter().take(limit).collect();
    let returned_count = results.len();

    SearchResponse {
        total_index: index.entries.len(),
        matched_count,
        returned_count,
        backend_filter: if backend_str.trim().is_empty() {
            "all".to_string()
        } else {
            backend_str.trim().to_ascii_lowercase()
        },
        query: query.to_string(),
        results,
    }
}

fn html_page(stats: &RegistryStats) -> String {
    format!(
        r#"<!doctype html>
<html lang="bn">
<head>
  <meta charset="utf-8" />
  <title>NeuroAster Registry Search & Backend Filter</title>
  <style>
    body {{ font-family: system-ui, sans-serif; margin: 24px; background: #0f172a; color: #e2e8f0; }}
    .bar {{ display: flex; gap: 10px; flex-wrap: wrap; margin: 16px 0; }}
    input, select, button {{ padding: 8px 12px; border-radius: 6px; border: 1px solid #334155; background: #1e293b; color: #f8fafc; font-size: 14px; }}
    button {{ background: #2563eb; border-color: #3b82f6; cursor: pointer; font-weight: 600; }}
    .stats {{ display: flex; gap: 12px; flex-wrap: wrap; font-size: 13px; color: #94a3b8; margin-bottom: 12px; }}
    .chip {{ background: #1e293b; padding: 6px 10px; border-radius: 6px; border: 1px solid #334155; }}
    table {{ width: 100%; border-collapse: collapse; margin-top: 12px; font-size: 13px; }}
    th, td {{ text-align: left; padding: 8px; border-bottom: 1px solid #1e293b; }}
    th {{ color: #93c5fd; }}
  </style>
</head>
<body>
  <h2>NeuroAster Registry Search ({total} Libraries)</h2>
  <div class="stats">
    <span class="chip">Total: <b>{total}</b></span>
    <span class="chip">AVR: <b>{avr}</b></span>
    <span class="chip">PLC: <b>{plc}</b></span>
    <span class="chip">WASM: <b>{wasm}</b></span>
    <span class="chip">LLVM: <b>{llvm}</b></span>
    <span class="chip">Verilog: <b>{verilog}</b></span>
  </div>
  <div class="stats" style="color:#cbd5e1;">
    <span class="chip">Linux: <b>8492</b></span>
    <span class="chip">Windows: <b>7090</b></span>
    <span class="chip">Android: <b>8072</b></span>
    <span class="chip">Rust/FFI: <b>5259</b></span>
    <span class="chip">Verify: <b>30</b></span>
    <span class="chip">Embedded: <b>15297</b></span>
  </div>
  <div class="bar">
    <input id="q" type="text" placeholder="Search name, category, snn_step, nn_mac..." />
    <select id="backend">
      <option value="all">All Backends</option>
      <option value="avr">AVR</option>
      <option value="plc">PLC</option>
      <option value="wasm">WASM</option>
      <option value="llvm">LLVM</option>
      <option value="verilog">Verilog</option>
    </select>
    <input id="limit" type="number" value="50" min="1" max="5000" style="width:90px" />
    <button onclick="doSearch()">Search</button>
  </div>
  <div id="summary"></div>
  <table>
    <thead><tr><th>Mask</th><th>Name</th><th>Category</th><th>Primitives</th></tr></thead>
    <tbody id="rows"></tbody>
  </table>
  <script>
    async function doSearch() {{
      const q = encodeURIComponent(document.getElementById('q').value);
      const backend = encodeURIComponent(document.getElementById('backend').value);
      const limit = encodeURIComponent(document.getElementById('limit').value || '50');
      const res = await fetch(`/api/search?q=${{q}}&backend=${{backend}}&limit=${{limit}}`);
      const data = await res.json();
      document.getElementById('summary').innerText =
        `Matched: ${{data.matched_count}} | Showing: ${{data.returned_count}} | Backend: ${{data.backend_filter}}`;
      const tbody = document.getElementById('rows');
      tbody.innerHTML = data.results.map(r => `
        <tr>
          <td>${{r.backend_mask.toString(2).padStart(5, '0')}}</td>
          <td><b>${{r.name}}</b></td>
          <td>${{r.category}}</td>
          <td>${{(r.primitives || []).join(', ')}}</td>
        </tr>
      `).join('');
    }}
    doSearch();
  </script>
</body>
</html>"#,
        total = stats.total_libraries,
        avr = stats.avr_count,
        plc = stats.plc_count,
        wasm = stats.wasm_count,
        llvm = stats.llvm_count,
        verilog = stats.verilog_count,
    )
}

fn handle_client(mut stream: TcpStream, index: Arc<RegistryIndex>) {
    let mut reader = BufReader::new(&stream);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() {
        return;
    }
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(n) if n <= 2 => break,
            _ => {}
        }
    }

    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let target = parts[1];
    let path_only = target.split('?').next().unwrap_or("/");

    if path_only.starts_with("/api/search") {
        let (q, backend, limit) = parse_query_params(target);
        let payload = run_search(&index, &q, &backend, limit);
        let body = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n{}",
            body.as_bytes().len(),
            body
        );
        let _ = stream.write_all(response.as_bytes());
    } else if path_only.starts_with("/api/stats") {
        let body = serde_json::to_string(&index.stats).unwrap_or_else(|_| "{}".to_string());
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.as_bytes().len(),
            body
        );
        let _ = stream.write_all(response.as_bytes());
    } else {
        let body = html_page(&index.stats);
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.as_bytes().len(),
            body
        );
        let _ = stream.write_all(response.as_bytes());
    }
    let _ = stream.flush();
}

fn main() {
    let index_path = "C:\\Users\\hp\\NeuroAster-Next\\registry\\index.json";
    let raw = fs::read_to_string(index_path)
        .expect("registry/index.json not found. Run `asterpm reindex` first.");
    let parsed: RegistryIndex = serde_json::from_str(&raw)
        .expect("Failed to parse registry/index.json");

    println!(
        "Loaded {} libraries into memory (AVR={}, PLC={}, WASM={}, LLVM={}, Verilog={})",
        parsed.entries.len(),
        parsed.stats.avr_count,
        parsed.stats.plc_count,
        parsed.stats.wasm_count,
        parsed.stats.llvm_count,
        parsed.stats.verilog_count,
    );

    let shared_index = Arc::new(parsed);
    let addr = "127.0.0.1:7878";
    let listener = TcpListener::bind(addr).expect("Failed to bind 127.0.0.1:7878");
    println!("NeuroAster Registry Web Server running at http://{}", addr);

    for stream in listener.incoming().flatten() {
        let idx_clone = Arc::clone(&shared_index);
        std::thread::spawn(move || handle_client(stream, idx_clone));
    }
}
