use aster_compiler::static_safety::{
    ArrayAccessCheck, FunctionFrameSummary, IntRange, StaticSafetyAnalyzer, TargetMemoryBudget,
};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StdCompletionEntry {
    pub label: &'static str,
    pub detail: &'static str,
    pub insert_text: &'static str,
    pub documentation: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspSafetyDiagnostic {
    pub line: u32,
    pub code: &'static str,
    pub severity: u8, // 1 = Error, 2 = Warning
    pub message: String,
}

/// Bilingual (Bangla & English) stdlib completion catalog for `std::hal`, `std::io`, and `std::math`
pub fn collect_stdlib_completions() -> Vec<StdCompletionEntry> {
    vec![
        StdCompletionEntry {
            label: "std::hal",
            detail: "Hardware Abstraction Layer (8255 PPI / GPIO / ADC)",
            insert_text: "std::hal",
            documentation: "Provides gpio_mode, digital_write, digital_read, adc_read, and delay_ms for Intel 8085A and POSIX targets.",
        },
        StdCompletionEntry {
            label: "std::io",
            detail: "Serial & Console I/O (8251 USART / POSIX)",
            insert_text: "std::io",
            documentation: "Provides uart_init, uart_write_byte, uart_read_byte, print, and println.",
        },
        StdCompletionEntry {
            label: "std::math",
            detail: "Deterministic Embedded & Fixed-Point Math",
            insert_text: "std::math",
            documentation: "Provides clamp, abs_i16, mul_q8_8, and saturating_add_u8 without floating-point overhead.",
        },
        StdCompletionEntry {
            label: "std::hal::gpio_mode",
            detail: "fn(pin: u8, mode: u8)",
            insert_text: "std::hal::gpio_mode(${1:pin}, ${2:OUTPUT})",
            documentation: "Configure a GPIO pin as INPUT (0) or OUTPUT (1).",
        },
        StdCompletionEntry {
            label: "std::hal::digital_write",
            detail: "fn(pin: u8, value: u8)",
            insert_text: "std::hal::digital_write(${1:pin}, ${2:HIGH})",
            documentation: "Write HIGH (1) or LOW (0) to an output pin.",
        },
        StdCompletionEntry {
            label: "std::hal::ডিজিটাল_লিখুন",
            detail: "কাজ(পিন: বাইট, মান: বাইট)",
            insert_text: "std::hal::ডিজিটাল_লিখুন(${1:পিন}, ${2:উচ্চ})",
            documentation: "আউটপুট পিনে উচ্চ (HIGH) বা নিম্ন (LOW) সিগন্যাল পাঠায়।",
        },
        StdCompletionEntry {
            label: "std::hal::adc_read",
            detail: "fn(channel: u8) -> u8",
            insert_text: "std::hal::adc_read(${1:0})",
            documentation: "Read an 8-bit sample from the memory-mapped ADC.",
        },
        StdCompletionEntry {
            label: "std::io::uart_init",
            detail: "fn(baud_divisor: u16)",
            insert_text: "std::io::uart_init(${1:9600})",
            documentation: "Initialize the 8251 USART or host serial port.",
        },
        StdCompletionEntry {
            label: "std::io::println",
            detail: "fn(msg: str)",
            insert_text: "std::io::println(\"${1:hello}\")",
            documentation: "Write a line to USART / stdout.",
        },
        StdCompletionEntry {
            label: "std::math::clamp",
            detail: "fn(val: i16, min: i16, max: i16) -> i16",
            insert_text: "std::math::clamp(${1:val}, ${2:0}, ${3:255})",
            documentation: "Clamp a signed 16-bit integer to [min, max].",
        },
        StdCompletionEntry {
            label: "std::math::সীমাবদ্ধ",
            detail: "কাজ(মান: পূর্ণসংখ্যা, সর্বনিম্ন: পূর্ণসংখ্যা, সর্বোচ্চ: পূর্ণসংখ্যা) -> পূর্ণসংখ্যা",
            insert_text: "std::math::সীমাবদ্ধ(${1:মান}, ${2:০}, ${3:২৫৫})",
            documentation: "মানকে নির্দিষ্ট সর্বনিম্ন ও সর্বোচ্চ সীমার মধ্যে রাখে।",
        },
        StdCompletionEntry {
            label: "std::math::mul_q8_8",
            detail: "fn(a: i16, b: i16) -> i16",
            insert_text: "std::math::mul_q8_8(${1:a}, ${2:b})",
            documentation: "Multiply two Q8.8 fixed-point numbers without hardware FPU.",
        },
    ]
}

/// Analyze an Aster buffer and return LSP diagnostics (`E0901`–`E0904`)
pub fn analyze_document_safety(source: &str, is_8085: bool) -> Vec<LspSafetyDiagnostic> {
    let budget = if is_8085 {
        TargetMemoryBudget::intel_8085()
    } else {
        TargetMemoryBudget::embedded_mcu(4096)
    };
    let mut analyzer = StaticSafetyAnalyzer::new(budget);

    let mut current_fn: Option<String> = None;
    let mut current_line: u32 = 0;
    let mut fn_lines = std::collections::HashMap::<String, u32>::new();
    let mut local_bytes: usize = 0;
    let mut callees = BTreeSet::<String>::new();
    let mut known_arrays = std::collections::HashMap::<String, usize>::new();

    for (idx, raw_line) in source.lines().enumerate() {
        let line_no = idx as u32;
        let line = raw_line.trim();

        // Detect function start: `fn foo(` or `কাজ foo(`
        let fn_header = line
            .strip_prefix("fn ")
            .or_else(|| line.strip_prefix("কাজ "));
        if let Some(rest) = fn_header {
            if let Some(prev) = current_fn.take() {
                analyzer.register_function(FunctionFrameSummary {
                    name: prev,
                    local_bytes,
                    saved_reg_pairs: 2,
                    callees: std::mem::take(&mut callees),
                });
            }
            let name = rest
                .split('(')
                .next()
                .unwrap_or("anonymous")
                .trim()
                .to_string();
            fn_lines.insert(name.clone(), line_no);
            current_fn = Some(name);
            current_line = line_no;
            local_bytes = 4;
            continue;
        }

        if let Some(ref fn_name) = current_fn {
            if line.starts_with("let ") || line.starts_with("ধরি ") {
                local_bytes += 2;
                // Detect fixed array declarations like `let buf[16]`
                if let (Some(lb), Some(rb)) = (line.find('['), line.find(']')) {
                    if rb > lb + 1 {
                        if let Ok(len) = line[lb + 1..rb].trim().parse::<usize>() {
                            let arr_name = line[..lb]
                                .split_whitespace()
                                .last()
                                .unwrap_or("arr")
                                .trim_end_matches(':')
                                .to_string();
                            known_arrays.insert(arr_name, len);
                        }
                    }
                }
            }

            // Detect direct calls `foo(` inside body
            if !line.starts_with("//") {
                for token in line.split(|c: char| !c.is_alphanumeric() && c != '_' && c != ':') {
                    if !token.is_empty()
                        && token != "if"
                        && token != "while"
                        && token != "for"
                        && token != "যদি"
                        && token != "যতক্ষণ"
                        && line.contains(&format!("{}(", token))
                    {
                        callees.insert(token.to_string());
                    }
                }
            }

            // Detect static array indexing `arr[idx]`
            if let (Some(lb), Some(rb)) = (line.find('['), line.find(']')) {
                if rb > lb + 1 && !line.starts_with("let ") && !line.starts_with("ধরি ") {
                    let arr_name = line[..lb]
                        .split(|c: char| !c.is_alphanumeric() && c != '_')
                        .last()
                        .unwrap_or("")
                        .to_string();
                    if let (Some(&len), Ok(index_val)) = (
                        known_arrays.get(&arr_name),
                        line[lb + 1..rb].trim().parse::<i64>(),
                    ) {
                        analyzer.register_array_access(ArrayAccessCheck {
                            function: fn_name.clone(),
                            array_name: arr_name,
                            array_len: len,
                            index_range: IntRange::exact(index_val),
                        });
                        let _ = current_line;
                    }
                }
            }
        }
    }

    if let Some(last) = current_fn.take() {
        analyzer.register_function(FunctionFrameSummary {
            name: last,
            local_bytes,
            saved_reg_pairs: 2,
            callees,
        });
    }

    let entry = if fn_lines.contains_key("main") {
        "main"
    } else if let Some(first_fn) = fn_lines.keys().next() {
        first_fn.as_str()
    } else {
        return Vec::new();
    };

    match analyzer.verify_all(entry) {
        Ok(_) => Vec::new(),
        Err(diags) => diags
            .into_iter()
            .map(|d| LspSafetyDiagnostic {
                line: *fn_lines.get(&d.function).unwrap_or(&0),
                code: d.code,
                severity: 1,
                message: format!("[{}] {}", d.code, d.message),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lsp_surfaces_8085_recursion_and_oob_diagnostics() {
        let src = r#"
fn main() {
    let buf[4] = 0;
    buf[5] = 1;
    spin();
}

fn spin() {
    spin();
}
"#;
        let diags = analyze_document_safety(src, true);
        let codes: BTreeSet<&str> = diags.iter().map(|d| d.code).collect();
        assert!(codes.contains("E0902"), "expected E0902 upper OOB");
        assert!(codes.contains("E0904"), "expected E0904 recursion cycle");
    }

    #[test]
    fn lsp_provides_bilingual_stdlib_completions() {
        let items = collect_stdlib_completions();
        assert!(items.iter().any(|c| c.label == "std::hal::digital_write"));
        assert!(items.iter().any(|c| c.label == "std::hal::ডিজিটাল_লিখুন"));
        assert!(items.iter().any(|c| c.label == "std::math::সীমাবদ্ধ"));
    }
}
