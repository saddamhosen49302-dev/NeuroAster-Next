use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

fn frame(body: &str) -> Vec<u8> {
    format!("Content-Length: {}\r\n\r\n{}", body.len(), body).into_bytes()
}

fn spawn_frame_reader(mut stdout: std::process::ChildStdout) -> mpsc::Receiver<Result<String, String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = Vec::new();
        let mut chunk = [0_u8; 256];
        loop {
            let header_end = loop {
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    break pos + 4;
                }
                match stdout.read(&mut chunk) {
                    Ok(0) => {
                        let _ = tx.send(Err("EOF reading LSP header".into()));
                        return;
                    }
                    Ok(n) => buf.extend_from_slice(&chunk[..n]),
                    Err(e) => {
                        let _ = tx.send(Err(format!("read header error: {e}")));
                        return;
                    }
                }
            };

            let header = String::from_utf8_lossy(&buf[..header_end]);
            let Some(len) = header.lines().find_map(|l| {
                let low = l.to_ascii_lowercase();
                low.strip_prefix("content-length:")
                    .and_then(|v| v.trim().parse::<usize>().ok())
            }) else {
                let _ = tx.send(Err(format!("missing Content-Length in: {header}")));
                return;
            };

            let mut body = buf[header_end..].to_vec();
            buf.clear();
            while body.len() < len {
                match stdout.read(&mut chunk) {
                    Ok(0) => {
                        let _ = tx.send(Err("EOF reading LSP body".into()));
                        return;
                    }
                    Ok(n) => body.extend_from_slice(&chunk[..n]),
                    Err(e) => {
                        let _ = tx.send(Err(format!("read body error: {e}")));
                        return;
                    }
                }
            }

            if body.len() > len {
                buf.extend_from_slice(&body[len..]);
                body.truncate(len);
            }

            let msg = String::from_utf8_lossy(&body).into_owned();
            if tx.send(Ok(msg)).is_err() {
                return;
            }
        }
    });
    rx
}

fn recv_response_for_id(
    rx: &mpsc::Receiver<Result<String, String>>,
    expected_id: u64,
    timeout: Duration,
    seen: &mut Vec<String>,
) -> Result<String, String> {
    let needle_a = format!("\"id\":{expected_id}");
    let needle_b = format!("\"id\": {expected_id}");
    let deadline = Instant::now() + timeout;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(format!("timeout waiting for id={expected_id}; seen={seen:?}"));
        }
        match rx.recv_timeout(left) {
            Ok(Ok(msg)) => {
                seen.push(msg.clone());
                if msg.contains(&needle_a) || msg.contains(&needle_b) {
                    return Ok(msg);
                }
            }
            Ok(Err(e)) => return Err(format!("{e}; seen={seen:?}")),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                return Err(format!("timeout waiting for id={expected_id}; seen={seen:?}"));
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(format!("reader disconnected; seen={seen:?}"));
            }
        }
    }
}

fn drain_diagnostics(
    rx: &mpsc::Receiver<Result<String, String>>,
    timeout: Duration,
    seen: &mut Vec<String>,
) -> Vec<String> {
    let deadline = Instant::now() + timeout;
    let mut diags = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        match rx.recv_timeout(left.min(Duration::from_millis(150))) {
            Ok(Ok(msg)) => {
                seen.push(msg.clone());
                if msg.contains("textDocument/publishDiagnostics") {
                    diags.push(msg);
                }
            }
            Ok(Err(_)) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if !diags.is_empty() {
                    break;
                }
            }
        }
    }
    diags
}

#[test]
fn stdio_initialize_diagnostics_and_shutdown_smoke() {
    let bin = env!("CARGO_BIN_EXE_aster-lsp");
    let mut child = Command::new(bin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn aster-lsp");

    let mut stdin = child.stdin.take().expect("stdin");
    let stdout = child.stdout.take().expect("stdout");
    let rx = spawn_frame_reader(stdout);
    let mut seen = Vec::new();

    let init_req = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":null,"capabilities":{}}}"#;
    stdin.write_all(&frame(init_req)).expect("write initialize");
    stdin.flush().expect("flush initialize");

    let resp = recv_response_for_id(&rx, 1, Duration::from_secs(5), &mut seen)
        .unwrap_or_else(|e| {
            let _ = child.kill();
            panic!("initialize failed: {e}");
        });
    assert!(resp.contains("\"id\":1"), "unexpected init response: {resp}");

    let initialized_notif = r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#;
    stdin.write_all(&frame(initialized_notif)).expect("write initialized");
    stdin.flush().expect("flush initialized");

    let uri = "file:///C:/Users/hp/NeuroAster-Next/smoke_check.aster";
    let did_open = format!(
        r#"{{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{{"textDocument":{{"uri":"{uri}","languageId":"aster","version":1,"text":"fn main() {{ let x = 1; }}\\n"}}}}}}"#
    );
    stdin.write_all(&frame(&did_open)).expect("write didOpen");
    stdin.flush().expect("flush didOpen");

    let open_diags = drain_diagnostics(&rx, Duration::from_secs(2), &mut seen);
    assert!(
        !open_diags.is_empty(),
        "expected publishDiagnostics after didOpen; seen={seen:?}"
    );

    let did_change = format!(
        r#"{{"jsonrpc":"2.0","method":"textDocument/didChange","params":{{"textDocument":{{"uri":"{uri}","version":2}},"contentChanges":[{{"text":"fn main() {{\\n"}}]}}}}"#
    );
    stdin.write_all(&frame(&did_change)).expect("write didChange");
    stdin.flush().expect("flush didChange");

    let change_diags = drain_diagnostics(&rx, Duration::from_secs(2), &mut seen);
    assert!(
        !change_diags.is_empty(),
        "expected publishDiagnostics after didChange; seen={seen:?}"
    );

    let shutdown_req = r#"{"jsonrpc":"2.0","id":2,"method":"shutdown","params":null}"#;
    stdin.write_all(&frame(shutdown_req)).expect("write shutdown");
    stdin.flush().expect("flush shutdown");

    let sresp = recv_response_for_id(&rx, 2, Duration::from_secs(5), &mut seen)
        .unwrap_or_else(|e| {
            let _ = child.kill();
            panic!("shutdown failed: {e}");
        });
    assert!(sresp.contains("\"id\":2"), "unexpected shutdown response: {sresp}");

    let exit_notif = r#"{"jsonrpc":"2.0","method":"exit","params":null}"#;
    stdin.write_all(&frame(exit_notif)).expect("write exit");
    stdin.flush().expect("flush exit");
    drop(stdin);

    let status = child.wait().expect("wait exit");
    assert!(status.success(), "aster-lsp exited with {status}");
}