
# Aster LSP — Design

**Status:** pending implementation
**Estimate:** 4 sessions, ~2 weeks of focused work
**MVP target:** session 2 (diagnostics + formatting)

## Goal

Provide LSP support for Aster so VS Code, Neovim, and other editors get
live error highlighting, format-on-save, hover types, and go-to-definition.

## Investigation findings (2026-11-11, HEAD f956bc0)

### Available APIs in aster_compiler (directly usable)

| API | Use in LSP |
|---|---|
| `parser::parse_source(&str) -> Result<File, Vec<Diagnostic>>` | Parse stage |
| `sema::check(&File) -> Result<CheckResult, Vec<Diagnostic>>` | Sema stage |
| `format::format_file(&File) -> Result<String, String>` | Format on save |
| `Diagnostic { severity, message, span, code, help }` | 1:1 → LSP Diagnostic |
| `Span { start, end }` byte offsets | Convert to LSP line/character |
| **`CheckResult { globals: HashMap<String, SemTy>, diagnostics: Vec<Diagnostic> }`** | **Symbol table for top-level items** |

`CheckResult.globals` gives top-level item types → hover and go-to-def
for fn/struct/enum/trait names work without new sema API work. Locals
scoping is private; scope-at-offset API needed for full hover/autocomplete.

### File size distribution (performance validation)

- 121 Aster files in repo
- Median: 191 bytes
- Max: 6022 bytes (`smoke_tests/109_production_probe.ast`)

**Conclusion:** full re-parse + re-check on every keystroke is
imperceptible (median file ~200 bytes = sub-millisecond check). **No
incremental parsing needed for MVP.** Even 100KB file would be fine.

### Greenfield

No existing LSP scaffold. Workspace has no `tower-lsp` or `tokio`.
Both need to be added.

### Gaps for future sessions

- **Symbol-at-offset API:** `CheckResult.globals` only covers top-levels;
  locals live in `Checker::scopes` (private). Hover on `let x` and
  autocomplete inside bodies need a new pub API: `symbols_at_offset(&File,
  byte_offset) -> Vec<SymbolInfo>`. ~200 lines in sema.
- **Span → LSP Position conversion:** helper module, ~50 lines.
- **No multi-file workspace indexing:** `load_with_mods` handles single-root
  packages; LSP will need to re-load on file save. Acceptable for MVP
  (packages are small). Workspace-wide indexing deferred to session 4+.

## Architecture

tools/aster-lsp/
├── Cargo.toml           # workspace member, tower-lsp + tokio deps
└── src/
    ├── main.rs          # entry: clap args, tower_lsp::Server::stdio
    ├── backend.rs       # LanguageServer trait impl
    ├── position.rs      # Span <-> LSP Position/Character (UTF-16 aware)
    ├── diagnostics.rs   # parse -> validate -> specialize -> check pipeline
    ├── formatting.rs    # format_file -> textDocument/formatting
    ├── hover.rs         # (session 3) CheckResult.globals lookup
    └── goto_def.rs      # (session 3) span of definition site

### Dependencies

- tower-lsp = "0.20"      (LSP framework, stdio transport)
- tokio = { version = "1", features = ["full"] }
- serde + serde_json      (workspace deps already have these)

### Transport

stdio (LSP standard). Editor launches binary directly:

  [languageserver]
  command = "aster-lsp"
  filetypes = ["aster"]

### Diagnostics pipeline (mirrors tools/asterc main.rs)

1. read file content
2. parser::parse_source(&content)  -> if Err, publish errors, return
3. validate_generic_bounds(&file)  -> if non-empty, publish errors, return
4. specialize_generic_fns(&file)   -> silent (transforms only)
5. sema::check(&file)              -> publish errors + warnings
6. always clear diagnostics on next DidChange

Full re-check on each DidChange. Small files make this instant.
DidSave triggers format check (session 2 onward).

## Session plan (4 sessions, incremental, verified per session)

### Session 1 — Skeleton (2 hr)

- Create tools/aster-lsp/ crate + Cargo.toml with tower-lsp, tokio
- Add to workspace members
- backend.rs: impl LanguageServer with initialize, shutdown, exit
  (no request handlers yet)
- main.rs: tower_lsp::Server::stdio(), block_on(serve)
- Verify: `aster-lsp --help` runs; a minimal LSP client (e.g.
  `nvim --headless` or `vscode-languageserver-node` test harness)
  can initialize + shutdown cleanly. No crashes.

Commit: `lsp: skeleton — tower-lsp, initialize/shutdown only`

### Session 2 — Diagnostics + format (MVP) (3-4 hr)

- backend.rs: textDocument/didOpen, didChange, didSave handlers
- diagnostics.rs: full pipeline, emit tower_lsp::lsp_types::Diagnostic
  with Severity::Error/Warning/Information
- position.rs: byte offset -> line/character via source traversal
  (UTF-16 aware for correctness on non-ASCII)
- formatting.rs: textDocument/formatting -> Edit covering whole doc
- editor capabilities: textDocumentSync = incremental not needed for
  small files; formattingProvider = true

Verify with real editor:
  - Open smoke_tests/115_result_enum.ast in VS Code / Nvim
  - Six sema errors appear at correct line/col, correct severity
  - :Format on save removes trailing whitespace / normalizes indent
  - Fixing code clears diagnostics live

Commit: `lsp: diagnostics + formatting MVP`

### Session 3 — Hover + go-to-def (top-level) (3-4 hr)

- hover.rs: on textDocument/hover, get byte offset -> CheckResult.globals
  lookup -> markdown formatted (fn signature, struct fields, enum variants,
  trait methods)
- goto_def.rs: on textDocument/definition, find nearest identifier around
  offset, look up in globals -> return its span
- Locals (let bindings) NOT included session 3 — scope-at-offset API
  deferred to session 4.

Verify:
  - Hover over `safe_div` -> shows `fn safe_div(a: int, b: int) -> Result<int,string>`
  - Hover over `Result` -> shows enum definition
  - Ctrl-click `safe_div` in main -> jumps to fn declaration

Commit: `lsp: hover + go-to-definition for top-level symbols`

### Session 4 — Locals + autocomplete (4-6 hr)

- New sema API: `symbols_at_offset(&File, byte_offset) -> Vec<SymbolInfo>`
  where SymbolInfo { name, ty, span, kind: Param | Local | Global | Field }
- hover.rs extended: use symbols_at_offset for let/param hover
- autocomplete.rs: prefix match from symbols_at_offset + globals + enum
  variants + struct fields (context-dependent)
- signature_help.rs: on `(` after fn call, show params

Commit: `lsp: locals hover, autocomplete, signature help`

## Non-goals (out of MVP scope)

- Multi-workspace indexing (single-file at a time is fine for now)
- Semantic tokens (nice for highlighting, deferred)
- Code actions / quickfixes (deferred)
- Find references / rename (needs full symbol table first)
- Inlay hints (types on let, deferred)
- Debugger integration (separate project entirely)
- Publishing to VS Code Marketplace / writing client extension

## Non-goals (never)

- LSP for multi-target — syntax/sema identical across C/WASM/AVR targets,
  one LSP serves all. Diagnostics reflect sema state, not codegen.

## Verification discipline (per session, from tonight's B.1 experience)

- Each session ends with a commit
- Commit message contains actual captured output (editor logs, LSP wire
  traces, or manual verification transcript)
- If a session's scope expands 2x+ during implementation, STOP, update
  this doc, defer sub-features to next session. B.1.3 rescope (15 -> 80-120
  lines) is the pattern: real work > estimate, document it, don't ship
  broken.
- No commits with placeholder text (`<paste>`, `TODO`, `TBD`).

## Cross-references

- B.1 generic enum design: docs/B1_generic_enum_specialization.md
- Compiler public API: compiler/src/lib.rs
- Reference CLI tool implementation: tools/asterc/src/main.rs
- Diagnostic rendering (reuse colorization approach): 
  tools/asterc/src/main.rs render_diag
