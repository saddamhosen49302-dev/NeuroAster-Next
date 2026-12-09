use aster_compiler::manifest::{CompileTarget, ModuleResolver, ResolvedModule};
use aster_compiler::static_safety::{
    FunctionFrameSummary, StaticSafetyAnalyzer, TargetMemoryBudget,
};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct ProjectBuildContext {
    pub package_name: String,
    pub package_version: String,
    pub target: CompileTarget,
    pub entry_file: PathBuf,
    pub resolved_modules: Vec<ResolvedModule>,
    pub worst_case_stack_bytes: usize,
}

pub fn parse_target_flag(raw: &str) -> Option<CompileTarget> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "8085" | "i8085" | "intel8085" => Some(CompileTarget::I8085),
        "arm64" | "aarch64" | "ios" | "android" => Some(CompileTarget::Arm64),
        "verilog" | "rtl" | "fpga" => Some(CompileTarget::Verilog),
        "onnx" | "ai" => Some(CompileTarget::Onnx),
        "c" | "native" | "posix" => Some(CompileTarget::NativeC),
        _ => None,
    }
}

pub fn collect_std_imports(source: &str) -> Vec<String> {
    let mut imports = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim().trim_end_matches(';').trim();
        let path_part = trimmed
            .strip_prefix("import ")
            .or_else(|| trimmed.strip_prefix("আনয়ন "));
        if let Some(mod_path) = path_part {
            let clean = mod_path.trim();
            if clean.starts_with("std::") && !imports.contains(&clean.to_string()) {
                imports.push(clean.to_string());
            }
        }
    }
    imports
}

pub fn prepare_and_verify_project(
    manifest_path: &Path,
    target_override: Option<CompileTarget>,
) -> Result<ProjectBuildContext, String> {
    let manifest = ModuleResolver::load_manifest(manifest_path)?;
    let target = target_override.unwrap_or(manifest.package.target);

    let project_root = manifest_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    let stdlib_root = if project_root.join("stdlib").exists() {
        project_root.join("stdlib")
    } else {
        PathBuf::from("stdlib")
    };

    let entry_file = project_root.join(&manifest.package.entry);
    let entry_source = fs::read_to_string(&entry_file)
        .map_err(|e| format!("Failed to read entry source '{}': {}", entry_file.display(), e))?;

    let mut resolver = ModuleResolver::new(project_root, &stdlib_root, target);
    let mut resolved_modules = Vec::new();
    for imp in collect_std_imports(&entry_source) {
        if let Some(resolved) = resolver.resolve_import(&imp)? {
            resolved_modules.push(resolved);
        }
    }

    let budget = match target {
        CompileTarget::I8085 => TargetMemoryBudget::intel_8085(),
        CompileTarget::Arm64 => TargetMemoryBudget::embedded_mcu(4096),
        _ => TargetMemoryBudget::embedded_mcu(65536),
    };

    let mut analyzer = StaticSafetyAnalyzer::new(budget);
    let mut main_callees = BTreeSet::new();
    for m in &resolved_modules {
        main_callees.insert(m.logical_path.clone());
    }

    analyzer.register_function(FunctionFrameSummary {
        name: "main".to_string(),
        local_bytes: 8,
        saved_reg_pairs: 2,
        callees: main_callees,
    });

    let worst_case_stack_bytes = analyzer.verify_all("main").map_err(|diags| {
        diags
            .into_iter()
            .map(|d| format!("[{}] in `{}`: {}", d.code, d.function, d.message))
            .collect::<Vec<_>>()
            .join("\n")
    })?;

    Ok(ProjectBuildContext {
        package_name: manifest.package.name,
        package_version: manifest.package.version,
        target,
        entry_file,
        resolved_modules,
        worst_case_stack_bytes,
    })
}

pub fn try_run_manifest_cli(args: &[String]) -> Option<Result<(), String>> {
    let manifest_idx = args.iter().position(|a| a == "--manifest" || a == "-m")?;
    let manifest_path = args
        .get(manifest_idx + 1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("aster.toml"));

    let target_override = args
        .iter()
        .position(|a| a == "--target" || a == "-t")
        .and_then(|idx| args.get(idx + 1))
        .and_then(|val| parse_target_flag(val));

    Some(
        prepare_and_verify_project(&manifest_path, target_override).map(|ctx| {
            println!(
                "[asterc] Verified '{}' v{} (target: {:?}, entry: {})",
                ctx.package_name,
                ctx.package_version,
                ctx.target,
                ctx.entry_file.display()
            );
            println!(
                "[asterc] Static safety passed: worst-case stack = {} bytes",
                ctx.worst_case_stack_bytes
            );
            for m in &ctx.resolved_modules {
                println!(
                    "  -> Linked {} ({:?}) | driver: {:?}",
                    m.logical_path, m.ast_interface, m.native_impl
                );
            }
        }),
    )
}
