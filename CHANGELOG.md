# Changelog

All notable changes to **NeuroAster-Next** (`aster` / `asterc`) are documented in this file.

## [0.1.0-alpha.41] - 2026-12-08

### Added
- **Bilingual Bangla & English AI Pipeline**: Native support for Bangla keywords (`ফাংশন মূল()`, `সংরক্ষণ`, `দেখাও`, `ফেরত`) with `Tensor`, `nn::Sequential`, `nn::Linear`, `nn::ReLU`, and `snn::LIFLayer`.
- **Custom `.onnx` Upload & Native GEMM Runtime**: Added `.onnx` model upload support in `aster_web` playground and native C99 `TensorProto` weight parsing + matrix multiplication (`GEMM`) + `argmax` inference.
- **Verilog RTL Co-Design (`--target verilog`)**: Synthesizable Verilog RTL emission for SNN and hardware acceleration workflows.
- **Local Documentation & Tracking**: Added `README.md`, `README.bn.md`, `.github/FUNDING.yml`, and `v0.1.0-alpha.41` release tracking.
