use crate::nll_borrow_checker::{BlockId, BorrowKind, ControlFlowGraph, Statement, Terminator, VarId, Place};

/// CFG বিল্ডারের জন্য লাইটওয়েট এক্সপ্রেশন রিপ্রেজেন্টেশন
#[derive(Debug, Clone)]
pub enum CfgExpr {
    Var(VarId),
    Borrow { source: VarId, kind: BorrowKind },
    Literal,
    BinaryOp(Box<CfgExpr>, Box<CfgExpr>),
    Call { callee: VarId, args: Vec<CfgExpr> },
}

/// Aster AST-এর মূল কন্ট্রোল-ফ্লো এবং ভ্যারিয়েবল অপারেশন নোড
#[derive(Debug, Clone)]
pub enum CfgAstNode {
    Let {
        name: VarId,
        init: Option<CfgExpr>,
    },
    Assign {
        target: VarId,
        value: CfgExpr,
    },
    ExprStmt(CfgExpr),
    If {
        cond: CfgExpr,
        then_branch: Vec<CfgAstNode>,
        else_branch: Option<Vec<CfgAstNode>>,
    },
    While {
        cond: CfgExpr,
        body: Vec<CfgAstNode>,
    },
    Block(Vec<CfgAstNode>),
    Return(Option<CfgExpr>),
}

pub struct CfgBuilder {
    pub cfg: ControlFlowGraph,
    current_block: BlockId,
    current_stmts: Vec<Statement>,
}

impl CfgBuilder {
    pub fn new() -> Self {
        let mut cfg = ControlFlowGraph::new();
        // এন্ট্রি ব্লক (Block #0) রিজার্ভ করা
        let entry = cfg.add_block(Vec::new(), Terminator::Return);
        Self {
            cfg,
            current_block: entry,
            current_stmts: Vec::new(),
        }
    }

    /// নতুন একটি ফাঁকা বেসিক ব্লক তৈরি করে তার আইডি রিটার্ন করে
    fn new_block(&mut self) -> BlockId {
        self.cfg.add_block(Vec::new(), Terminator::Return)
    }

    /// বর্তমান ব্লকের জমে থাকা স্টেটমেন্টগুলো সেভ করে টার্মিনেটর সেট করে
    fn seal_current_block(&mut self, terminator: Terminator) {
        let stmts = std::mem::take(&mut self.current_stmts);
        self.cfg.blocks[self.current_block].statements = stmts;
        self.cfg.blocks[self.current_block].terminator = terminator;
    }

    /// এক্সপ্রেশনের ভেতর থেকে ভ্যারিয়েবল রিড (Use) বের করে বর্তমান ব্লকে যোগ করে
    fn lower_expr(&mut self, expr: &CfgExpr, assign_target: Option<&VarId>) {
        match expr {
            CfgExpr::Var(v) => {
                self.current_stmts.push(Statement::Use(Place::from(v.clone())));
            }
            CfgExpr::Borrow { source, kind } => {
                if let Some(target) = assign_target {
                    self.current_stmts.push(Statement::Borrow {
                        target: Place::from(target.clone()),
                        source: Place::from(source.clone()),
                        kind: kind.clone(),
                    });
                } else {
                    // টেম্পোরারি রেফারেন্সের ক্ষেত্রেও সোর্স রিড হিসেবে চিহ্নিত হবে
                    self.current_stmts.push(Statement::Use(Place::from(source.clone())));
                }
            }
            CfgExpr::Literal => {}
            CfgExpr::BinaryOp(lhs, rhs) => {
                self.lower_expr(lhs, None);
                self.lower_expr(rhs, None);
            }
            CfgExpr::Call { callee, args } => {
                self.current_stmts.push(Statement::Use(Place::from(callee.clone())));
                for arg in args {
                    self.lower_expr(arg, None);
                }
            }
        }
    }

    /// কন্ডিশন এক্সপ্রেশন প্রসেস করে কন্ডিশন ভ্যারিয়েবলের নাম রিটার্ন করে
    fn lower_condition(&mut self, cond: &CfgExpr) -> VarId {
        match cond {
            CfgExpr::Var(v) => {
                self.current_stmts.push(Statement::Use(Place::from(v.clone())));
                v.clone()
            }
            other => {
                self.lower_expr(other, None);
                "__cond_tmp".to_string()
            }
        }
    }

    /// AST নোড লিস্টকে পর্যায়ক্রমে বেসিক ব্লকে রূপান্তর করে
    pub fn lower_nodes(&mut self, nodes: &[CfgAstNode]) {
        for node in nodes {
            match node {
                CfgAstNode::Let { name, init } => {
                    self.current_stmts.push(Statement::Assign(Place::from(name.clone())));
                    if let Some(expr) = init {
                        self.lower_expr(expr, Some(name));
                    }
                }
                CfgAstNode::Assign { target, value } => {
                    // যদি ডানপাশে সরাসরি Borrow থাকে তবে সেটি আগে প্রসেস হবে
                    match value {
                        CfgExpr::Borrow { .. } => {
                            self.current_stmts.push(Statement::Mutate(Place::from(target.clone())));
                            self.lower_expr(value, Some(target));
                        }
                        _ => {
                            self.lower_expr(value, None);
                            self.current_stmts.push(Statement::Mutate(Place::from(target.clone())));
                        }
                    }
                }
                CfgAstNode::ExprStmt(expr) => {
                    self.lower_expr(expr, None);
                }
                CfgAstNode::Block(inner) => {
                    self.lower_nodes(inner);
                }
                CfgAstNode::If { cond, then_branch, else_branch } => {
                    let cond_var = self.lower_condition(cond);
                    let then_bb = self.new_block();
                    let else_bb = self.new_block();
                    let merge_bb = self.new_block();

                    // বর্তমান ব্লক থেকে Branch করে then বা else ব্লকে পাঠানো
                    self.seal_current_block(Terminator::Branch {
                        cond: cond_var,
                        true_bb: then_bb,
                        false_bb: else_bb,
                    });

                    // Then ব্লক বিল্ড করা
                    self.current_block = then_bb;
                    self.lower_nodes(then_branch);
                    self.seal_current_block(Terminator::Goto(merge_bb));

                    // Else ব্লক বিল্ড করা
                    self.current_block = else_bb;
                    if let Some(else_nodes) = else_branch {
                        self.lower_nodes(else_nodes);
                    }
                    self.seal_current_block(Terminator::Goto(merge_bb));

                    // পরবর্তী কোডের জন্য Merge ব্লকে ফিরে আসা
                    self.current_block = merge_bb;
                }
                CfgAstNode::While { cond, body } => {
                    let header_bb = self.new_block();
                    let body_bb = self.new_block();
                    let exit_bb = self.new_block();

                    // বর্তমান ব্লক থেকে লুপ হেডারে জাম্প
                    self.seal_current_block(Terminator::Goto(header_bb));

                    // লুপ হেডারে কন্ডিশন চেক
                    self.current_block = header_bb;
                    let cond_var = self.lower_condition(cond);
                    self.seal_current_block(Terminator::Branch {
                        cond: cond_var,
                        true_bb: body_bb,
                        false_bb: exit_bb,
                    });

                    // লুপ বডি শেষে আবার হেডারে ব্যাক-এজ (Back-edge)
                    self.current_block = body_bb;
                    self.lower_nodes(body);
                    self.seal_current_block(Terminator::Goto(header_bb));

                    // লুপ থেকে বের হয়ে এক্সিট ব্লকে যাওয়া
                    self.current_block = exit_bb;
                }
                CfgAstNode::Return(expr) => {
                    if let Some(e) = expr {
                        self.lower_expr(e, None);
                    }
                    self.seal_current_block(Terminator::Return);
                    // রিটার্নের পর কোনো আনরিচেবল কোড থাকলে তার জন্য নতুন ডামি ব্লক
                    self.current_block = self.new_block();
                }
            }
        }
    }

    /// বিল্ডিং শেষ করে চূড়ান্ত ControlFlowGraph রিটার্ন করে
    pub fn build(mut self, root_nodes: &[CfgAstNode]) -> ControlFlowGraph {
        self.lower_nodes(root_nodes);
        self.seal_current_block(Terminator::Return);
        self.cfg
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_if_else_nll_borrow_safe() {
        // let mut x = 10;
        // if cond {
        //     let r = &mut x;
        //     use(r);
        // } else {
        //     x = 20;
        // }
        // use(x);
        let ast = vec![
            CfgAstNode::Let { name: "x".into(), init: Some(CfgExpr::Literal) },
            CfgAstNode::If {
                cond: CfgExpr::Var("cond".into()),
                then_branch: vec![
                    CfgAstNode::Let {
                        name: "r".into(),
                        init: Some(CfgExpr::Borrow { source: "x".into(), kind: BorrowKind::Mutable }),
                    },
                    CfgAstNode::ExprStmt(CfgExpr::Var("r".into())),
                ],
                else_branch: Some(vec![
                    CfgAstNode::Assign { target: "x".into(), value: CfgExpr::Literal },
                ]),
            },
            CfgAstNode::ExprStmt(CfgExpr::Var("x".into())),
        ];

        let cfg = CfgBuilder::new().build(&ast);
        assert!(cfg.check_borrows().is_ok());
    }

    #[test]
    fn test_while_loop_cfg_structure() {
        // let mut count = 0;
        // while count {
        //     let r = &count;
        //     use(r);
        //     count = 1;
        // }
        let ast = vec![
            CfgAstNode::Let { name: "count".into(), init: Some(CfgExpr::Literal) },
            CfgAstNode::While {
                cond: CfgExpr::Var("count".into()),
                body: vec![
                    CfgAstNode::Let {
                        name: "r".into(),
                        init: Some(CfgExpr::Borrow { source: "count".into(), kind: BorrowKind::Shared }),
                    },
                    CfgAstNode::ExprStmt(CfgExpr::Var("r".into())),
                    CfgAstNode::Assign { target: "count".into(), value: CfgExpr::Literal },
                ],
            },
        ];

        let cfg = CfgBuilder::new().build(&ast);
        assert!(cfg.check_borrows().is_ok());
    }
}
