use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackendFlag {
    Avr     = 1 << 0, // 0b0000_0001
    Plc     = 1 << 1, // 0b0000_0010
    Wasm    = 1 << 2, // 0b0000_0100
    Llvm    = 1 << 3, // 0b0000_1000
    Verilog = 1 << 4, // 0b0001_0000
}

impl BackendFlag {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "avr" => Some(Self::Avr),
            "plc" | "plc_st" => Some(Self::Plc),
            "wasm" => Some(Self::Wasm),
            "llvm" => Some(Self::Llvm),
            "verilog" | "hdl" => Some(Self::Verilog),
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SupportTier {
    Native,
    Emulated,
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryIndexEntry {
    pub id: u32,
    pub name: String,
    pub version: String,
    pub category: String,
    pub rel_path: String,
    pub backend_mask: u8,
    pub avr: SupportTier,
    pub plc: SupportTier,
    pub wasm: SupportTier,
    pub llvm: SupportTier,
    pub verilog: SupportTier,
    pub primitives: Vec<String>,
    pub est_flash_bytes: u32,
    pub est_lut_count: u32,
}

impl LibraryIndexEntry {
    #[inline]
    pub fn supports(&self, flag: BackendFlag) -> bool {
        (self.backend_mask & (flag as u8)) != 0
    }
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

#[derive(Default, Debug)]
struct ScanFeatures {
    has_snn_step: bool,
    has_nn_mac: bool,
    has_heap_alloc: bool,
    has_float_ops: bool,
    has_unbounded_loop: bool,
    has_recursion: bool,
    has_io_or_os: bool,
    has_hw_pin_or_clock: bool,
    has_c_ffi: bool,
    source_bytes: usize,
}

/// রিকার্সিভলি সব প্যাকেজ ডিরেক্টরি (যেখানে aster.toml বা .ast ফাইল আছে) খুঁজে বের করে
fn discover_library_dirs(root: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut stack = vec![root.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };

        let mut is_pkg = false;
        let mut subdirs = Vec::new();

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                subdirs.push(path);
            } else if let Some(fname) = path.file_name().and_then(|s| s.to_str()) {
                if fname == "aster.toml" || fname.ends_with(".ast") || fname.ends_with(".aster") {
                    is_pkg = true;
                }
            }
        }

        if is_pkg && dir != root {
            dirs.push(dir);
        } else {
            stack.extend(subdirs);
        }
    }

    dirs
}

/// প্রতিটি প্যাকেজের .ast, .aster, module.c এবং aster.toml পড়ে ফিচার বিশ্লেষণ করে
fn scan_library_sources(lib_dir: &Path) -> ScanFeatures {
    let mut features = ScanFeatures::default();
    let mut stack = vec![lib_dir.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if ext != "ast" && ext != "aster" && ext != "c" && ext != "toml" {
                continue;
            }
            if ext == "c" {
                features.has_c_ffi = true;
            }
            let Ok(src) = fs::read_to_string(&path) else {
                continue;
            };
            features.source_bytes += src.len();

            if src.contains("snn_step") {
                features.has_snn_step = true;
            }
            if src.contains("nn_mac") {
                features.has_nn_mac = true;
            }
            if src.contains("Box::")
                || src.contains("Vec::")
                || src.contains("alloc(")
                || src.contains("malloc(")
                || src.contains("calloc(")
                || src.contains("String::")
            {
                features.has_heap_alloc = true;
            }
            if src.contains("f32")
                || src.contains("f64")
                || src.contains("float ")
                || src.contains("double ")
                || src.contains("sinf(")
                || src.contains("expf(")
                || src.contains("tanhf(")
            {
                features.has_float_ops = true;
            }
            if src.contains("while ") || src.contains("while(") || src.contains("loop {") {
                features.has_unbounded_loop = true;
            }
            if src.contains("std::fs")
                || src.contains("std::net")
                || src.contains("std::thread")
                || src.contains("<stdio.h>")
                || src.contains("fopen(")
                || src.contains("socket(")
            {
                features.has_io_or_os = true;
            }
            if src.contains("gpio_")
                || src.contains("pwm_")
                || src.contains("pid(")
                || src.contains("PORTB")
                || src.contains("DDRB")
            {
                features.has_hw_pin_or_clock = true;
            }

            for line in src.lines() {
                let trimmed = line.trim();
                if let Some(rest) = trimmed.strip_prefix("fn ") {
                    if let Some((fn_name, _)) = rest.split_once('(') {
                        let fn_name = fn_name.trim();
                        let call_pat = format!("{}(", fn_name);
                        if !fn_name.is_empty() && src.matches(&call_pat).count() > 1 {
                            features.has_recursion = true;
                        }
                    }
                }
            }
        }
    }

    features
}

fn classify_backends(
    f: &ScanFeatures,
) -> (u8, SupportTier, SupportTier, SupportTier, SupportTier, SupportTier) {
    let mut mask: u8 = 0;

    // 1. AVR: হিপ বা OS কল থাকলে Unsupported; ফ্লোট থাকলে Emulated
    let avr = if f.has_heap_alloc || f.has_io_or_os {
        SupportTier::Unsupported
    } else if f.has_float_ops {
        mask |= BackendFlag::Avr as u8;
        SupportTier::Emulated
    } else {
        mask |= BackendFlag::Avr as u8;
        SupportTier::Native
    };

    // 2. PLC (Structured Text): ডিটারমিনিস্টিক হতে হবে — হিপ, রিকার্সন, আনবাউন্ডেড লুপ বা OS নিষিদ্ধ
    let plc = if f.has_heap_alloc || f.has_recursion || f.has_unbounded_loop || f.has_io_or_os {
        SupportTier::Unsupported
    } else {
        mask |= BackendFlag::Plc as u8;
        SupportTier::Native
    };

    // 3. WASM: OS কল বা হার্ডওয়্যার পিন না থাকলে Native
    let wasm = if f.has_io_or_os {
        SupportTier::Unsupported
    } else if f.has_hw_pin_or_clock {
        mask |= BackendFlag::Wasm as u8;
        SupportTier::Emulated
    } else {
        mask |= BackendFlag::Wasm as u8;
        SupportTier::Native
    };

    // 4. LLVM: পূর্ণাঙ্গ নেটিভ টার্গেট
    let llvm = if f.has_hw_pin_or_clock {
        mask |= BackendFlag::Llvm as u8;
        SupportTier::Emulated
    } else {
        mask |= BackendFlag::Llvm as u8;
        SupportTier::Native
    };

    // 5. Verilog: সিন্থেসাইজেবল হার্ডওয়্যার — হিপ, ফ্লোট, রিকার্সন বা OS কল নিষিদ্ধ
    let verilog = if f.has_heap_alloc || f.has_float_ops || f.has_recursion || f.has_io_or_os {
        SupportTier::Unsupported
    } else {
        mask |= BackendFlag::Verilog as u8;
        SupportTier::Native
    };

    (mask, avr, plc, wasm, llvm, verilog)
}

pub fn build_multi_root_registry_index(roots: &[&Path], out_dir: &Path) -> io::Result<RegistryIndex> {
    let start = Instant::now();
    let mut all_dirs: Vec<(String, PathBuf)> = Vec::new();

    for root in roots {
        if !root.exists() {
            continue;
        }
        let root_tag = root
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("pkg")
            .to_string();
        for d in discover_library_dirs(root) {
            all_dirs.push((root_tag.clone(), d));
        }
    }

    let next_id = AtomicU32::new(1);
    let mut entries: Vec<LibraryIndexEntry> = all_dirs
        .par_iter()
        .map(|(root_tag, dir)| {
            let id = next_id.fetch_add(1, Ordering::Relaxed);
            let name = dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("unknown_lib")
                .to_string();

            let parent_cat = dir
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
                .unwrap_or("general");

            let category = if parent_cat == root_tag {
                root_tag.clone()
            } else {
                format!("{}/{}", root_tag, parent_cat)
            };

            let rel_path = dir.to_string_lossy().replace('\\', "/");
            let features = scan_library_sources(dir);
            let (backend_mask, avr, plc, wasm, llvm, verilog) = classify_backends(&features);

            let mut primitives = BTreeSet::new();
            if features.has_snn_step {
                primitives.insert("snn_step".to_string());
            }
            if features.has_nn_mac {
                primitives.insert("nn_mac".to_string());
            }
            if features.has_hw_pin_or_clock {
                primitives.insert("hw_io".to_string());
            }
            if features.has_c_ffi {
                primitives.insert("c_ffi".to_string());
            }
            if !features.has_float_ops {
                primitives.insert("fixed_point".to_string());
            }

            let est_flash_bytes = ((features.source_bytes / 2).max(64)) as u32;
            let est_lut_count = if verilog != SupportTier::Unsupported {
                ((features.source_bytes / 12).max(16)) as u32
            } else {
                0
            };

            LibraryIndexEntry {
                id,
                name,
                version: "0.1.0-alpha.59".to_string(),
                category,
                rel_path,
                backend_mask,
                avr,
                plc,
                wasm,
                llvm,
                verilog,
                primitives: primitives.into_iter().collect(),
                est_flash_bytes,
                est_lut_count,
            }
        })
        .collect();

    entries.sort_by(|a, b| a.name.cmp(&b.name));

    let stats = RegistryStats {
        total_libraries: entries.len(),
        avr_count: entries.iter().filter(|e| e.supports(BackendFlag::Avr)).count(),
        plc_count: entries.iter().filter(|e| e.supports(BackendFlag::Plc)).count(),
        wasm_count: entries.iter().filter(|e| e.supports(BackendFlag::Wasm)).count(),
        llvm_count: entries.iter().filter(|e| e.supports(BackendFlag::Llvm)).count(),
        verilog_count: entries.iter().filter(|e| e.supports(BackendFlag::Verilog)).count(),
        elapsed_ms: start.elapsed().as_millis(),
    };

    let index = RegistryIndex {
        schema_version: 1,
        stats,
        entries,
    };

    fs::create_dir_all(out_dir.join("by_backend"))?;
    let json_bytes = serde_json::to_vec(&index)
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
    fs::write(out_dir.join("index.json"), json_bytes)?;

    let stats_pretty = serde_json::to_string_pretty(&index.stats)
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
    fs::write(out_dir.join("stats.json"), stats_pretty)?;

    for (b_name, flag) in [
        ("avr", BackendFlag::Avr),
        ("plc", BackendFlag::Plc),
        ("wasm", BackendFlag::Wasm),
        ("llvm", BackendFlag::Llvm),
        ("verilog", BackendFlag::Verilog),
    ] {
        let ids: Vec<String> = index
            .entries
            .iter()
            .filter(|e| e.supports(flag))
            .map(|e| format!("{}\t{}", e.id, e.name))
            .collect();
        fs::write(
            out_dir.join("by_backend").join(format!("{}.idx", b_name)),
            ids.join("\n"),
        )?;
    }

    Ok(index)
}

pub fn search_libraries<'a>(
    index: &'a RegistryIndex,
    query: &str,
    target_backend: Option<BackendFlag>,
    limit: usize,
) -> Vec<&'a LibraryIndexEntry> {
    let q = query.trim().to_ascii_lowercase();
    index
        .entries
        .iter()
        .filter(|entry| {
            if let Some(flag) = target_backend {
                if !entry.supports(flag) {
                    return false;
                }
            }
            if q.is_empty() {
                return true;
            }
            entry.name.to_ascii_lowercase().contains(&q)
                || entry.category.to_ascii_lowercase().contains(&q)
                || entry.primitives.iter().any(|p| p.contains(&q))
        })
        .take(limit)
        .collect()
}
