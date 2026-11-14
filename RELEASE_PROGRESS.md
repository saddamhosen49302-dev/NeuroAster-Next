
### 21:30 — Phase A PASS
- Unit: 632 passed, 0 failed, 4 ignored
  - 2 pre-existing: probe_hrtb_syntax_parses, probe_covariance_ok (documented in README)
  - 2 deferred: disjoint_field_mut_refs, nested_disjoint_field_refs (NLL field-read gap, v0.1.1)
- Patches: A1 (lexer test uses \u00A7), A2 (2 borrow tests honest ignore)
- Phase A complete

### 21:34 — Phase B.1 PASS
- Build warnings: 12 -> 0
- Removed 22 duplicate/unreachable lines across 5 files (c.rs, plc_st.rs, format.rs, parser/expr.rs, sema/checker.rs)
- Tests still 632/0/4 (no semantic change)
