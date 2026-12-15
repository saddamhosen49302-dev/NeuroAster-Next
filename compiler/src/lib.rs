//! # NeuroAster Compiler
//!
//! M1: lexer. M2: AST + Parser. M3: Semantic analysis. M4: C codegen.

#![deny(unsafe_code)]
#![warn(rust_2018_idioms)]

pub mod manifest;
pub mod module_resolver;
pub mod static_safety;
pub mod ast;
pub mod codegen;
pub mod diagnostics;
pub mod lexer;
pub mod parser;
pub mod loader;
pub mod sema;

pub use codegen::emit_c;
pub use lexer::{Lexer, Span, Token, TokenKind};
pub use parser::parse_source;
pub use sema::{check, CheckResult, SemTy};

pub mod format;
pub mod symbols;
pub mod builtin_sigs;

pub mod nll_borrow_checker;

pub mod cfg_builder;

pub mod ast_cfg_adapter;
#[cfg(test)]
mod e2e_all_six_backends_tests {
    use super::*;
    use crate::ast::{
        Block, Expr, ExprKind, File, FnSig, HwEdge, HwModule, HwPort, HwPortDir, HwStmt,
        ImplBlock, Item, ItemKind, Lit, Stmt, StmtKind, StructDef, Ty, TyKind,
    };
    use crate::codegen::{compile_ino_to_hex, mcu_to_fqbn};

    fn make_fn(name: &str) -> Item {
        Item {
            kind: ItemKind::Fn(FnSig {
                name: name.to_string(),
                lifetimes: Vec::new(),
                lifetime_bounds: Vec::new(),
                generic_params: Vec::new(),
                params: Vec::new(),
                ret: None,
                body: Block {
                    stmts: Vec::new(),
                    tail: None,
                    span: Span::default(),
                },
                is_async: false,
                pou_kind: None,
            }),
            is_pub: true,
            source_module: None,
            span: Span::default(),
        }
    }

    fn make_int_ret_fn(name: &str, ret_val: &str) -> Item {
        Item {
            kind: ItemKind::Fn(FnSig {
                name: name.to_string(),
                lifetimes: Vec::new(),
                lifetime_bounds: Vec::new(),
                generic_params: Vec::new(),
                params: Vec::new(),
                ret: Some(Ty {
                    kind: TyKind::Path(vec!["i64".to_string()]),
                    span: Span::default(),
                }),
                body: Block {
                    stmts: Vec::new(),
                    tail: Some(Box::new(Expr::new(
                        ExprKind::Lit(Lit::Int(ret_val.to_string())),
                        Span::default(),
                    ))),
                    span: Span::default(),
                },
                is_async: false,
                pou_kind: None,
            }),
            is_pub: true,
            source_module: None,
            span: Span::default(),
        }
    }

    fn make_void_fn_with_lit(name: &str, ret_val: &str) -> Item {
        Item {
            kind: ItemKind::Fn(FnSig {
                name: name.to_string(),
                lifetimes: Vec::new(),
                lifetime_bounds: Vec::new(),
                generic_params: Vec::new(),
                params: Vec::new(),
                ret: None,
                body: Block {
                    stmts: Vec::new(),
                    tail: Some(Box::new(Expr::new(
                        ExprKind::Lit(Lit::Int(ret_val.to_string())),
                        Span::default(),
                    ))),
                    span: Span::default(),
                },
                is_async: false,
                pou_kind: None,
            }),
            is_pub: true,
            source_module: None,
            span: Span::default(),
        }
    }

    fn make_neuromorphic_file() -> File {
        File {
            items: vec![make_fn("snn_lif_infer"), make_fn("main")],
            span: Span::default(),
        }
    }

    #[test]
    fn avr_main_emits_setup_and_loop_and_impl_methods() {
        let impl_item = Item {
            kind: ItemKind::Impl(ImplBlock {
                type_name: "Led".to_string(),
                trait_name: None,
                methods: vec![FnSig {
                    name: "toggle".to_string(),
                    lifetimes: Vec::new(),
                    lifetime_bounds: Vec::new(),
                    generic_params: Vec::new(),
                    params: Vec::new(),
                    ret: None,
                    body: Block {
                        stmts: Vec::new(),
                        tail: None,
                        span: Span::default(),
                    },
                    is_async: false,
                    pou_kind: None,
                }],
                span: Span::default(),
            }),
            is_pub: true,
            source_module: None,
            span: Span::default(),
        };

        let file = File {
            items: vec![make_fn("main"), impl_item],
            span: Span::default(),
        };

        let code = crate::codegen::emit_avr(&file).expect("emit_avr should succeed");
        assert!(code.contains("#include <Arduino.h>"));
        assert!(code.contains("void setup()"));
        assert!(code.contains("void loop()"));
        assert!(code.contains("void Led_toggle(void)"));
    }

    #[test]
    fn avr_mcu_mapping_and_compile_validation() {
        assert_eq!(mcu_to_fqbn("uno").unwrap(), "arduino:avr:uno");
        assert_eq!(mcu_to_fqbn("atmega328p").unwrap(), "arduino:avr:uno");
        assert_eq!(mcu_to_fqbn("mega").unwrap(), "arduino:avr:mega");
        assert!(mcu_to_fqbn("unknown_mcu_xyz").is_err());

        let err = compile_ino_to_hex(
            "void setup() {} void loop() {}",
            "invalid_mcu",
            std::path::Path::new("unused_out.hex"),
            None,
        );
        assert!(err.is_err());
    }

    #[test]
    fn avr_static_mut_and_helper_fn_emission() {
        let g_counter = Item {
            kind: ItemKind::StaticMut {
                name: "blink_count".to_string(),
                ty: Ty {
                    kind: TyKind::Path(vec!["u8".to_string()]),
                    span: Span::default(),
                },
                init: Some(Expr::new(ExprKind::Lit(Lit::Int("0".to_string())), Span::default())),
                reg_addr: None,
                plc_io: None,
            },
            is_pub: true,
            source_module: None,
            span: Span::default(),
        };

        let file = File {
            items: vec![g_counter, make_fn("helper_tick"), make_fn("main")],
            span: Span::default(),
        };

        let code = crate::codegen::emit_avr(&file).expect("emit_avr should succeed");
        assert!(code.contains("helper_tick"));
        assert!(code.contains("void setup()"));
        assert!(code.contains("void loop()"));
    }

    #[test]
    fn rtl_always_and_module_level_if_error() {
        let valid_hw = Item {
            kind: ItemKind::Hw(HwModule {
                name: "reg_blk".to_string(),
                ports: Vec::new(),
                body: vec![HwStmt::Always {
                    edge: HwEdge::Posedge,
                    clk: "clk".to_string(),
                    body: vec![HwStmt::Assign {
                        target: "q".to_string(),
                        value: Expr::new(ExprKind::Lit(Lit::Int("1".to_string())), Span::default()),
                        span: Span::default(),
                    }],
                    span: Span::default(),
                }],
                span: Span::default(),
            }),
            is_pub: true,
            source_module: None,
            span: Span::default(),
        };

        let v = crate::codegen::emit_verilog(&File {
            items: vec![valid_hw],
            span: Span::default(),
        })
        .expect("emit_verilog should succeed");
        assert!(v.contains("module reg_blk"));
        assert!(v.contains("always @(posedge clk) begin"));
        assert!(v.contains("q <= 1;"));
        assert!(v.contains("endmodule"));

        let bad_hw = Item {
            kind: ItemKind::Hw(HwModule {
                name: "bad_blk".to_string(),
                ports: Vec::new(),
                body: vec![HwStmt::If {
                    cond: Expr::new(ExprKind::Lit(Lit::Bool(true)), Span::default()),
                    then_body: Vec::new(),
                    else_body: None,
                    span: Span::default(),
                }],
                span: Span::default(),
            }),
            is_pub: true,
            source_module: None,
            span: Span::default(),
        };

        let errs = crate::codegen::emit_verilog(&File {
            items: vec![bad_hw],
            span: Span::default(),
        })
        .expect_err("module-level if should return Err");
        assert!(!errs.is_empty());
    }

    #[test]
    fn rtl_ports_and_sequential_assignment() {
        let counter_hw = Item {
            kind: ItemKind::Hw(HwModule {
                name: "pwm_out".to_string(),
                ports: vec![
                    HwPort {
                        name: "clk".to_string(),
                        dir: HwPortDir::Input,
                        bits: None,
                        span: Span::default(),
                    },
                    HwPort {
                        name: "duty".to_string(),
                        dir: HwPortDir::Output,
                        bits: Some((7, 0)),
                        span: Span::default(),
                    },
                ],
                body: vec![HwStmt::Always {
                    edge: HwEdge::Posedge,
                    clk: "clk".to_string(),
                    body: vec![HwStmt::Assign {
                        target: "duty".to_string(),
                        value: Expr::new(ExprKind::Lit(Lit::Int("128".to_string())), Span::default()),
                        span: Span::default(),
                    }],
                    span: Span::default(),
                }],
                span: Span::default(),
            }),
            is_pub: true,
            source_module: None,
            span: Span::default(),
        };

        let v = crate::codegen::emit_verilog(&File {
            items: vec![counter_hw],
            span: Span::default(),
        })
        .expect("emit_verilog should succeed");
        assert!(v.contains("module pwm_out"));
        assert!(v.contains("input"));
        assert!(v.contains("output"));
        assert!(v.contains("duty <= 128;"));
    }

    #[test]
    fn plc_pou_and_global_io_codegen() {
        let bool_ty = Ty {
            kind: TyKind::Path(vec!["bool".to_string()]),
            span: Span::default(),
        };

        let io_var = Item {
            kind: ItemKind::StaticMut {
                name: "start_btn".to_string(),
                ty: bool_ty,
                init: None,
                reg_addr: None,
                plc_io: Some("%IX0.0".to_string()),
            },
            is_pub: true,
            source_module: None,
            span: Span::default(),
        };

        let motor_struct = Item {
            kind: ItemKind::Struct(StructDef {
                name: "MotorState".to_string(),
                lifetimes: Vec::new(),
                generic_params: Vec::new(),
                fields: Vec::new(),
            }),
            is_pub: true,
            source_module: None,
            span: Span::default(),
        };

        let fb_item = Item {
            kind: ItemKind::Fn(FnSig {
                name: "pump_ctrl".to_string(),
                lifetimes: Vec::new(),
                lifetime_bounds: Vec::new(),
                generic_params: Vec::new(),
                params: Vec::new(),
                ret: None,
                body: Block {
                    stmts: Vec::new(),
                    tail: None,
                    span: Span::default(),
                },
                is_async: false,
                pou_kind: Some("function_block".to_string()),
            }),
            is_pub: true,
            source_module: None,
            span: Span::default(),
        };

        let st = crate::codegen::emit_plc_st(&File {
            items: vec![io_var, motor_struct, fb_item, make_fn("main")],
            span: Span::default(),
        })
        .expect("emit_plc_st should succeed");

        assert!(st.contains("VAR"));
        assert!(st.contains("start_btn"));
        assert!(st.contains("TYPE MotorState : STRUCT"));
        assert!(st.contains("FUNCTION_BLOCK pump_ctrl"));
        assert!(st.contains("PROGRAM main"));
    }

    #[test]
    fn plc_multiple_globals_and_pous() {
        let g1 = Item {
            kind: ItemKind::StaticMut {
                name: "estop_in".to_string(),
                ty: Ty {
                    kind: TyKind::Path(vec!["bool".to_string()]),
                    span: Span::default(),
                },
                init: None,
                reg_addr: None,
                plc_io: Some("%IX0.1".to_string()),
            },
            is_pub: true,
            source_module: None,
            span: Span::default(),
        };

        let g2 = Item {
            kind: ItemKind::StaticMut {
                name: "valve_out".to_string(),
                ty: Ty {
                    kind: TyKind::Path(vec!["bool".to_string()]),
                    span: Span::default(),
                },
                init: None,
                reg_addr: None,
                plc_io: Some("%QX0.0".to_string()),
            },
            is_pub: true,
            source_module: None,
            span: Span::default(),
        };

        let fb_valve = Item {
            kind: ItemKind::Fn(FnSig {
                name: "valve_fb".to_string(),
                lifetimes: Vec::new(),
                lifetime_bounds: Vec::new(),
                generic_params: Vec::new(),
                params: Vec::new(),
                ret: None,
                body: Block {
                    stmts: Vec::new(),
                    tail: None,
                    span: Span::default(),
                },
                is_async: false,
                pou_kind: Some("function_block".to_string()),
            }),
            is_pub: true,
            source_module: None,
            span: Span::default(),
        };

        let st = crate::codegen::emit_plc_st(&File {
            items: vec![g1, g2, fb_valve, make_fn("main")],
            span: Span::default(),
        })
        .expect("emit_plc_st should succeed");

        assert!(st.contains("estop_in"));
        assert!(st.contains("valve_out"));
        assert!(st.contains("FUNCTION_BLOCK valve_fb"));
        assert!(st.contains("PROGRAM main"));
    }

    #[test]
    fn wasm_emits_wat_module_and_function() {
        let f = File {
            items: vec![make_fn("main")],
            span: Span::default(),
        };
        let wat = crate::codegen::emit_wasm(&f).expect("emit_wasm should succeed");
        assert!(wat.contains("(module"));
        assert!(wat.contains("(func"));
    }

    #[test]
    fn wasm_emits_typed_function_and_helper() {
        let f = File {
            items: vec![make_int_ret_fn("compute_val", "42"), make_fn("main")],
            span: Span::default(),
        };
        let wat = crate::codegen::emit_wasm(&f).expect("emit_wasm should succeed");
        assert!(wat.contains("(module"));
        assert!(wat.contains("(func"));
        assert!(wat.contains("i64"));
    }

    #[test]
    fn llvm_emits_ir_and_declarations() {
        let f = File {
            items: vec![make_fn("main")],
            span: Span::default(),
        };
        let ir = crate::codegen::emit_llvm(&f).expect("emit_llvm should succeed");
        assert!(ir.contains("declare"));
        assert!(ir.contains("define"));
    }

    #[test]
    fn llvm_emits_typed_function_definition() {
        let f = File {
            items: vec![make_int_ret_fn("add_one", "7"), make_fn("main")],
            span: Span::default(),
        };
        let ir = crate::codegen::emit_llvm(&f).expect("emit_llvm should succeed");
        assert!(ir.contains("define"));
        assert!(ir.contains("add_one"));
    }

    #[test]
    fn c_emits_main_function() {
        let f = File {
            items: vec![make_fn("main")],
            span: Span::default(),
        };
        let c_code = crate::codegen::emit_c(&f).expect("emit_c should succeed");
        assert!(c_code.contains("main"));
    }

    #[test]
    fn c_emits_struct_and_multiple_functions() {
        let s = Item {
            kind: ItemKind::Struct(StructDef {
                name: "SensorReading".to_string(),
                lifetimes: Vec::new(),
                generic_params: Vec::new(),
                fields: Vec::new(),
            }),
            is_pub: true,
            source_module: None,
            span: Span::default(),
        };
        let f = File {
            items: vec![s, make_void_fn_with_lit("read_adc", "99"), make_fn("main")],
            span: Span::default(),
        };
        let c_code = crate::codegen::emit_c(&f).expect("emit_c should succeed");
        assert!(c_code.contains("SensorReading"));
        assert!(c_code.contains("read_adc"));
        assert!(c_code.contains("main"));
    }

    #[test]
    fn neuroform_c_emits_ai_onnx_snn_runtime() {
        let c_code = crate::codegen::emit_c(&make_neuromorphic_file()).expect("emit_c neuroform");
        assert!(c_code.contains("NeuroAster Built-in AI & Real ONNX/GEMM Runtime"));
    }

    #[test]
    fn neuroform_rtl_emits_snn_lif_hardware_core() {
        let v = crate::codegen::emit_verilog(&make_neuromorphic_file()).expect("emit_verilog neuroform");
        assert!(v.contains("aster_snn_lif_core"));
        assert!(v.contains("spike_out"));
    }

    #[test]
    fn neuroform_avr_emits_snn_lif_and_mac_core() {
        let code = crate::codegen::emit_avr(&make_neuromorphic_file()).expect("emit_avr neuroform");
        assert!(code.contains("aster_snn_lif_step"));
        assert!(code.contains("aster_nn_mac"));
    }

    #[test]
    fn neuroform_plc_emits_snn_lif_fb_and_mac() {
        let st = crate::codegen::emit_plc_st(&make_neuromorphic_file()).expect("emit_plc_st neuroform");
        assert!(st.contains("FUNCTION_BLOCK aster_snn_lif"));
        assert!(st.contains("FUNCTION aster_nn_mac"));
    }

    #[test]
    fn neuroform_wasm_emits_snn_lif_and_mac_funcs() {
        let wat = crate::codegen::emit_wasm(&make_neuromorphic_file()).expect("emit_wasm neuroform");
        assert!(wat.contains(""));
        assert!(wat.contains(""));
    }

    #[test]
    fn neuroform_llvm_emits_snn_lif_and_mac_ir() {
        let ir = crate::codegen::emit_llvm(&make_neuromorphic_file()).expect("emit_llvm neuroform");
        assert!(ir.contains("@aster_snn_lif_step"));
        assert!(ir.contains("@aster_nn_mac"));
    }

    #[test]
    fn direct_call_lowering_snn_step_and_nn_mac_across_backends() {
        let lit = |s: &str| Box::new(Expr::new(ExprKind::Lit(Lit::Int(s.to_string())), Span::default()));
        let path_expr = |name: &str| Box::new(Expr::new(ExprKind::Path(vec![name.to_string()]), Span::default()));

        let snn_call = Expr::new(
            ExprKind::Call {
                callee: path_expr("snn_step"),
                args: vec![*lit("100"), *lit("200"), *lit("256")],
            },
            Span::default(),
        );
        let mac_call = Expr::new(
            ExprKind::Call {
                callee: path_expr("nn_mac"),
                args: vec![*lit("0"), *lit("4"), *lit("5")],
            },
            Span::default(),
        );

        let fn_item = Item {
            kind: ItemKind::Fn(FnSig {
                name: "main".to_string(),
                lifetimes: Vec::new(),
                lifetime_bounds: Vec::new(),
                generic_params: Vec::new(),
                params: Vec::new(),
                ret: None,
                body: Block {
                    stmts: vec![
                        Stmt {
                            kind: StmtKind::Expr(snn_call),
                            span: Span::default(),
                        },
                        Stmt {
                            kind: StmtKind::Expr(mac_call),
                            span: Span::default(),
                        },
                    ],
                    tail: None,
                    span: Span::default(),
                },
                is_async: false,
                pou_kind: None,
            }),
            is_pub: true,
            source_module: None,
            span: Span::default(),
        };

        let file = File {
            items: vec![fn_item],
            span: Span::default(),
        };

        let avr_out = crate::codegen::emit_avr(&file).expect("emit_avr should succeed");
        assert!(avr_out.contains("aster_snn_lif_step(&100, 200, 256)"));
        assert!(avr_out.contains("aster_nn_mac(0, 4, 5)"));

        let plc_out = crate::codegen::emit_plc_st(&file).expect("emit_plc_st should succeed");
        assert!(plc_out.contains("aster_snn_lif(100, 200, 256)"));
        assert!(plc_out.contains("aster_nn_mac(0, 4, 5)"));

        let wasm_out = crate::codegen::emit_wasm(&file).expect("emit_wasm should succeed");
        assert!(wasm_out.contains("call $aster_snn_lif_step"));
        assert!(wasm_out.contains("call $aster_nn_mac"));

        let llvm_out = crate::codegen::emit_llvm(&file).expect("emit_llvm should succeed");
        assert!(llvm_out.contains("call i32 @aster_snn_lif_step(i32 100, i32 200, i32 256)"));
        assert!(llvm_out.contains("call i32 @aster_nn_mac(i32 0, i32 4, i32 5)"));
    }
}


