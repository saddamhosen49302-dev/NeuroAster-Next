pub mod indexer;

use indexer::{build_multi_root_registry_index, search_libraries, BackendFlag, RegistryIndex};
use std::env;
use std::fs;
use std::path::Path;

fn main() {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("help");

    match cmd {
        "reindex" => {
            let roots = [
                Path::new("C:\\Users\\hp\\NeuroAster-Next\\stdlib"),
                Path::new("C:\\Users\\hp\\NeuroAster-Next\\packages"),
                Path::new("C:\\Users\\hp\\NeuroAster-Next\\packages_extra_10k"),
                Path::new("C:\\Users\\hp\\NeuroAster-Next\\packages_avr_3k"),
                Path::new("C:\\Users\\hp\\NeuroAster-Next\\packages_pool_30k"),
                Path::new("C:\\Users\\hp\\NeuroAster-Next\\packages_win_lnx_and_stm_20k"),
                Path::new("C:\\Users\\hp\\NeuroAster-Next\\packages_py_bridge_30k"),
            ];
            let out_dir = Path::new("C:\\Users\\hp\\NeuroAster-Next\\registry");
            match build_multi_root_registry_index(&roots, out_dir) {
                Ok(idx) => {
                    println!("=== NeuroAster Registry Index Complete ===");
                    println!("Total Libraries : {}", idx.stats.total_libraries);
                    println!("Elapsed Time    : {} ms", idx.stats.elapsed_ms);
                    println!("AVR Compatible  : {}", idx.stats.avr_count);
                    println!("PLC Compatible  : {}", idx.stats.plc_count);
                    println!("WASM Compatible : {}", idx.stats.wasm_count);
                    println!("LLVM Compatible : {}", idx.stats.llvm_count);
                    println!("Verilog Ready   : {}", idx.stats.verilog_count);
                }
                Err(e) => eprintln!("Reindex error: {}", e),
            }
        }
        "search" => {
            let query = args.get(2).map(|s| s.as_str()).unwrap_or("");
            let backend = args.get(3).and_then(|b| BackendFlag::from_name(b));
            let limit: usize = args.get(4).and_then(|n| n.parse().ok()).unwrap_or(100);
            let raw = fs::read_to_string("C:\\Users\\hp\\NeuroAster-Next\\registry\\index.json")
                .expect("Run `asterpm reindex` first");
            let idx: RegistryIndex = serde_json::from_str(&raw).expect("Invalid index.json");

            let hits = search_libraries(&idx, query, backend, limit);
            println!("Showing {} matches (limit={}):", hits.len(), limit);
            for lib in hits {
                println!(
                    "  [mask={:05b}] {:<30} cat={:<28} prims={:?}",
                    lib.backend_mask, lib.name, lib.category, lib.primitives
                );
            }
        }
        _ => {
            println!("asterpm 0.1.0-alpha.59");
            println!("  asterpm reindex");
            println!("  asterpm search <query> [avr|plc|wasm|llvm|verilog] [limit]");
        }
    }
}
