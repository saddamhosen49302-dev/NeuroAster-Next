use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompileTarget {
    #[serde(rename = "8085")]
    I8085,
    Arm64,
    Verilog,
    Onnx,
    NativeC,
}

impl Default for CompileTarget {
    fn default() -> Self {
        CompileTarget::NativeC
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AsterManifest {
    pub package: PackageMeta,
    #[serde(default)]
    pub dependencies: BTreeMap<String, DependencySpec>,
    #[serde(default)]
    pub target: TargetTable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageMeta {
    pub name: String,
    pub version: String,
    #[serde(default = "default_edition")]
    pub edition: String,
    #[serde(default)]
    pub target: CompileTarget,
    #[serde(default = "default_entry")]
    pub entry: PathBuf,
}

fn default_edition() -> String {
    "2026".to_string()
}

fn default_entry() -> PathBuf {
    PathBuf::from("src/main.ast")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DependencySpec {
    Simple(String),
    Detailed {
        version: Option<String>,
        path: Option<PathBuf>,
        git: Option<String>,
        tag: Option<String>,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TargetTable {
    #[serde(rename = "8085", default)]
    pub i8085: Option<I8085TargetConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct I8085TargetConfig {
    #[serde(default)]
    pub hal: Option<I8085HalAddresses>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct I8085HalAddresses {
    #[serde(default = "default_ppi_base")]
    pub ppi_base: u16,
    #[serde(default = "default_usart_base")]
    pub usart_base: u16,
    #[serde(default = "default_adc_base")]
    pub adc_base: u16,
}

impl Default for I8085HalAddresses {
    fn default() -> Self {
        Self {
            ppi_base: default_ppi_base(),
            usart_base: default_usart_base(),
            adc_base: default_adc_base(),
        }
    }
}

const fn default_ppi_base() -> u16 { 0x8100 }
const fn default_usart_base() -> u16 { 0x8110 }
const fn default_adc_base() -> u16 { 0x8120 }

#[derive(Debug, Clone)]
pub struct ResolvedModule {
    pub logical_path: String,
    pub ast_interface: PathBuf,
    pub native_impl: Option<PathBuf>,
}

pub struct ModuleResolver {
    pub stdlib_root: PathBuf,
    pub project_root: PathBuf,
    pub target: CompileTarget,
    visited: HashSet<String>,
}

impl ModuleResolver {
    pub fn new(
        project_root: impl AsRef<Path>,
        stdlib_root: impl AsRef<Path>,
        target: CompileTarget,
    ) -> Self {
        Self {
            stdlib_root: stdlib_root.as_ref().to_path_buf(),
            project_root: project_root.as_ref().to_path_buf(),
            target,
            visited: HashSet::new(),
        }
    }

    pub fn load_manifest(manifest_path: impl AsRef<Path>) -> Result<AsterManifest, String> {
        let content = fs::read_to_string(manifest_path.as_ref())
            .map_err(|e| format!("Failed to read {}: {}", manifest_path.as_ref().display(), e))?;
        toml::from_str::<AsterManifest>(&content)
            .map_err(|e| format!("Invalid aster.toml syntax: {}", e))
    }

    pub fn resolve_import(&mut self, import_path: &str) -> Result<Option<ResolvedModule>, String> {
        let normalized = import_path.trim();
        if !self.visited.insert(normalized.to_string()) {
            return Ok(None);
        }

        if let Some(subpath) = normalized.strip_prefix("std::") {
            return self.resolve_std_module(normalized, subpath).map(Some);
        }

        Err(format!("Unsupported non-std module path: '{}'", normalized))
    }

    fn resolve_std_module(
        &self,
        logical_path: &str,
        subpath: &str,
    ) -> Result<ResolvedModule, String> {
        let module_name = subpath.split("::").next().unwrap_or(subpath);
        let dir_mod = self.stdlib_root.join(module_name).join("mod.ast");
        let file_mod = self.stdlib_root.join(format!("{}.ast", module_name));

        let ast_interface = if dir_mod.exists() {
            dir_mod
        } else if file_mod.exists() {
            file_mod
        } else {
            return Err(format!(
                "Standard library module '{}' not found in {}",
                logical_path,
                self.stdlib_root.display()
            ));
        };

        let native_impl = self.resolve_native_driver(module_name);

        Ok(ResolvedModule {
            logical_path: logical_path.to_string(),
            ast_interface,
            native_impl,
        })
    }

    fn resolve_native_driver(&self, module_name: &str) -> Option<PathBuf> {
        let mod_dir = self.stdlib_root.join(module_name);
        let candidate = match (self.target, module_name) {
            (CompileTarget::I8085, "hal") => mod_dir.join("i8085_hal.asm"),
            (CompileTarget::I8085, "io") => mod_dir.join("i8085_usart.asm"),
            (CompileTarget::I8085, "math") => mod_dir.join("i8085_math.asm"),
            (CompileTarget::NativeC | CompileTarget::Arm64, "hal") => mod_dir.join("hal_posix.c"),
            (CompileTarget::NativeC | CompileTarget::Arm64, "io") => mod_dir.join("io_posix.c"),
            (CompileTarget::NativeC | CompileTarget::Arm64, "math") => mod_dir.join("math_posix.c"),
            (CompileTarget::NativeC | CompileTarget::Arm64, single) => {
                self.stdlib_root.join(format!("{}.c", single))
            }
            _ => return None,
        };

        candidate.exists().then_some(candidate)
    }
}
