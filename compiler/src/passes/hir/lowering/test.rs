use parser::{
    ast::{self, ExprKind, StmtKind},
    spans::{Span, Spanned},
};

use crate::{
    CompileError,
    passes::hir::{
        lowering::HIRLowerer,
        types::{
            AssignLhs, BinOp, CompKind, FuncId, GlobalId, HirBlock, HirExpr, HirExprKind, HirStmt,
            LocalId, Program, Type, UnOp,
        },
    },
};

fn s<T>(node: T) -> Spanned<T> {
    Spanned {
        node,
        span: Span::DUMMY,
    }
}

fn lower_src(src: &str) -> Result<Program, CompileError> {
    let program = parser::parse(src).unwrap();
    let mut lowerer = HIRLowerer::new();
    lowerer.lower_program("main", program)
}

#[test]
fn non_declared_names_fail() {
    let expr = s(ExprKind::Name("a".to_string()));
    let mut tlowerer = HIRLowerer::new();
    assert!(tlowerer.lower_expr(expr).is_err());
}

#[test]
fn if_must_have_boolean() {
    let stmt = s(StmtKind::If {
        cond: s(ExprKind::IntLiteral(0)),
        then: vec![], // Bodies don't matter here; we only care about the condition
        else_: vec![],
    });

    let mut lowerer = HIRLowerer::new();
    assert!(lowerer.lower_stmt(stmt).is_err());
}

#[test]
fn while_must_have_boolean() {
    let stmt = s(StmtKind::While {
        cond: s(ExprKind::IntLiteral(0)),
        body: vec![], // Bodies don't matter here; we only care about the condition
    });

    let mut lowerer = HIRLowerer::new();
    assert!(lowerer.lower_stmt(stmt).is_err());
}

#[test]
fn var_must_have_correct_type() {
    let stmt = s(StmtKind::VarDecl {
        name: "test".to_string(),
        type_: Some(s("bool".to_string())),
        initializer: s(ExprKind::IntLiteral(0)),
    });
    let mut lowerer = HIRLowerer::new();
    assert!(lowerer.lower_stmt(stmt).is_err());
}

#[test]
fn function_must_have_correct_params() {
    let res = lower_src(
        r#"func test(a: int, b: int) -> int
    return a + b
func test2()
    return test()"#,
    );
    assert!(res.is_err());
}

#[test]
fn main_entry_and_name_mangling() {
    let prog = lower_src(
        r#"func add(a: int, b: int) -> int
    return a + b

func main()
    add(1, 2)"#,
    )
    .unwrap();

    assert_eq!(prog.functions.len(), 2);
    assert_eq!(prog.functions[0].name, "$$4main3add2iii");
    assert_eq!(prog.functions[0].return_type, Type::Int);
    assert_eq!(prog.functions[0].params, vec![LocalId(0), LocalId(1)]);
    assert_eq!(prog.functions[1].name, "__entry");
    assert_eq!(prog.functions[1].return_type, Type::Void);
}

#[test]
fn forward_function_call_succeeds() {
    let prog = lower_src(
        r#"func main() -> int
    return helper()

func helper() -> int
    return 42"#,
    )
    .unwrap();

    assert_eq!(
        prog.functions[0].body.stmts,
        vec![HirStmt::Return(Some(HirExpr {
            type_: Type::Int,
            kind: HirExprKind::Call(FuncId(1), vec![]),
        }))]
    );
}

#[test]
fn global_type_inference_and_mismatch() {
    let prog = lower_src(
        r#"var x = 10
func main() -> int
    return x"#,
    )
    .unwrap();

    assert_eq!(prog.globals.len(), 1);
    assert_eq!(prog.globals[0].id, GlobalId(0));
    assert_eq!(prog.globals[0].type_, Type::Int);

    let err = lower_src(r#"var bad: bool = 123"#);
    assert!(err.is_err());
}

#[test]
fn return_type_checking() {
    assert!(
        lower_src(
            r#"func f() -> int
    return true"#
        )
        .is_err()
    );
    assert!(
        lower_src(
            r#"func f()
    return 1"#
        )
        .is_err()
    );
    assert!(
        lower_src(
            r#"func f() -> int
    return"#
        )
        .is_err()
    );
    assert!(
        lower_src(
            r#"func f()
    return"#
        )
        .is_ok()
    );
}

#[test]
fn assignment_checks_existence_and_type() {
    let undef = s(StmtKind::Assignment(
        "missing".to_string(),
        None,
        s(ExprKind::IntLiteral(1)),
    ));
    let mut lowerer = HIRLowerer::new();
    assert!(lowerer.lower_stmt(undef).is_err());

    let local_mismatch = lower_src(
        r#"func main()
    var x = 1
    x = true"#,
    );
    assert!(local_mismatch.is_err());

    let global_mismatch = lower_src(
        r#"var g: int = 1
func main()
    g = "nope""#,
    );
    assert!(global_mismatch.is_err());
}

#[test]
fn block_scoping_and_shadowing() {
    let out_of_scope = lower_src(
        r#"func main()
    if true
        var inner = 1
    var x = inner"#,
    );
    assert!(out_of_scope.is_err());

    let prog = lower_src(
        r#"var x: int = 1
func main() -> bool
    var x = true
    return x"#,
    )
    .unwrap();

    assert_eq!(
        prog.functions[0].body.stmts[1],
        HirStmt::Return(Some(HirExpr {
            type_: Type::Bool,
            kind: HirExprKind::Local(LocalId(0)),
        }))
    );
}

#[test]
fn while_desugars_to_loop_with_cond_break() {
    let stmt = s(StmtKind::While {
        cond: s(ExprKind::BoolLiteral(true)),
        body: vec![s(StmtKind::Continue)],
    });
    let mut lowerer = HIRLowerer::new();
    let lowered = lowerer.lower_stmt(stmt).unwrap();

    assert_eq!(
        lowered,
        HirStmt::Loop(HirBlock {
            stmts: vec![
                HirStmt::Expr(HirExpr {
                    type_: Type::Void,
                    kind: HirExprKind::If {
                        cond: Box::new(HirExpr {
                            type_: Type::Bool,
                            kind: HirExprKind::BoolLiteral(true),
                        }),
                        then: HirBlock {
                            stmts: vec![],
                            tail: None,
                        },
                        else_: HirBlock {
                            stmts: vec![HirStmt::Break],
                            tail: None,
                        },
                    },
                }),
                HirStmt::Continue,
            ],
            tail: None,
        })
    );
}

#[test]
fn unary_ops_and_errors() {
    let mut lowerer = HIRLowerer::new();

    let neg_int = lowerer
        .lower_expr(s(ExprKind::UnOp(
            s(ast::UnOp::Negate),
            Box::new(s(ExprKind::IntLiteral(5))),
        )))
        .unwrap();
    assert_eq!(neg_int.type_, Type::Int);
    assert!(matches!(
        neg_int.kind,
        HirExprKind::Unary(UnOp::IntNegate, _)
    ));

    let neg_float = lowerer
        .lower_expr(s(ExprKind::UnOp(
            s(ast::UnOp::Negate),
            Box::new(s(ExprKind::FloatLiteral(1.5))),
        )))
        .unwrap();
    assert_eq!(neg_float.type_, Type::Float);
    assert!(matches!(
        neg_float.kind,
        HirExprKind::Unary(UnOp::FloatNegate, _)
    ));

    let not_bool = lowerer
        .lower_expr(s(ExprKind::UnOp(
            s(ast::UnOp::Not),
            Box::new(s(ExprKind::BoolLiteral(false))),
        )))
        .unwrap();
    assert_eq!(not_bool.type_, Type::Bool);
    assert!(matches!(
        not_bool.kind,
        HirExprKind::Unary(UnOp::BoolNot, _)
    ));

    assert!(
        lowerer
            .lower_expr(s(ExprKind::UnOp(
                s(ast::UnOp::Negate),
                Box::new(s(ExprKind::BoolLiteral(true))),
            )))
            .is_err()
    );
    assert!(
        lowerer
            .lower_expr(s(ExprKind::UnOp(
                s(ast::UnOp::Not),
                Box::new(s(ExprKind::IntLiteral(1))),
            )))
            .is_err()
    );
}

#[test]
fn binary_mixed_int_float_inserts_cast() {
    let mut lowerer = HIRLowerer::new();
    let expr = s(ExprKind::BinOp(
        Box::new(s(ExprKind::IntLiteral(1))),
        s(ast::BinOp::Add),
        Box::new(s(ExprKind::FloatLiteral(2.5))),
    ));
    let lowered = lowerer.lower_expr(expr).unwrap();

    assert_eq!(
        lowered,
        HirExpr {
            type_: Type::Float,
            kind: HirExprKind::Binary(
                BinOp::FloatAdd,
                Box::new(HirExpr {
                    type_: Type::Float,
                    kind: HirExprKind::Cast {
                        into: Type::Float,
                        expr: Box::new(HirExpr {
                            type_: Type::Int,
                            kind: HirExprKind::IntLiteral(1),
                        }),
                    },
                }),
                Box::new(HirExpr {
                    type_: Type::Float,
                    kind: HirExprKind::FloatLiteral(2.5),
                }),
            ),
        }
    );
}

#[test]
fn binary_invalid_operand_types_fail() {
    let mut lowerer = HIRLowerer::new();
    let cases = vec![
        (
            ExprKind::IntLiteral(1),
            ast::BinOp::Add,
            ExprKind::StringLiteral("a".to_string()),
        ),
        (
            ExprKind::BoolLiteral(true),
            ast::BinOp::Add,
            ExprKind::BoolLiteral(false),
        ),
        (
            ExprKind::StringLiteral("a".to_string()),
            ast::BinOp::Sub,
            ExprKind::StringLiteral("b".to_string()),
        ),
        (
            ExprKind::StringLiteral("a".to_string()),
            ast::BinOp::Lt,
            ExprKind::StringLiteral("b".to_string()),
        ),
        (
            ExprKind::IntLiteral(1),
            ast::BinOp::And,
            ExprKind::IntLiteral(2),
        ),
        (
            ExprKind::BoolLiteral(true),
            ast::BinOp::Or,
            ExprKind::IntLiteral(1),
        ),
    ];

    for (lhs, op, rhs) in cases {
        let expr = s(ExprKind::BinOp(Box::new(s(lhs)), s(op), Box::new(s(rhs))));
        assert!(lowerer.lower_expr(expr).is_err());
    }
}

#[test]
fn string_concat_and_equality() {
    let mut lowerer = HIRLowerer::new();

    let concat = lowerer
        .lower_expr(s(ExprKind::BinOp(
            Box::new(s(ExprKind::StringLiteral("a".to_string()))),
            s(ast::BinOp::Add),
            Box::new(s(ExprKind::StringLiteral("b".to_string()))),
        )))
        .unwrap();
    assert_eq!(concat.type_, Type::String);
    assert!(matches!(
        concat.kind,
        HirExprKind::BIFCall(ref name, _, _) if name == "$$3bif12stringConcat2sss"
    ));

    let eq = lowerer
        .lower_expr(s(ExprKind::BinOp(
            Box::new(s(ExprKind::StringLiteral("a".to_string()))),
            s(ast::BinOp::Eq),
            Box::new(s(ExprKind::StringLiteral("b".to_string()))),
        )))
        .unwrap();
    assert_eq!(eq.type_, Type::Bool);
    assert!(matches!(
        eq.kind,
        HirExprKind::BIFCall(ref name, _, _) if name == "$$3bif8stringEq2ssb"
    ));

    let ne = lowerer
        .lower_expr(s(ExprKind::BinOp(
            Box::new(s(ExprKind::StringLiteral("a".to_string()))),
            s(ast::BinOp::Ne),
            Box::new(s(ExprKind::StringLiteral("b".to_string()))),
        )))
        .unwrap();
    assert_eq!(ne.type_, Type::Bool);
    assert!(matches!(
        ne.kind,
        HirExprKind::Unary(UnOp::BoolNot, ref inner)
            if matches!(inner.kind, HirExprKind::BIFCall(ref name, _, _) if name == "$$3bif8stringEq2ssb")
    ));
}

#[test]
fn bool_equality_uses_int_compare() {
    let mut lowerer = HIRLowerer::new();

    let eq = lowerer
        .lower_expr(s(ExprKind::BinOp(
            Box::new(s(ExprKind::BoolLiteral(true))),
            s(ast::BinOp::Eq),
            Box::new(s(ExprKind::BoolLiteral(false))),
        )))
        .unwrap();
    assert_eq!(eq.type_, Type::Bool);
    assert!(matches!(
        eq.kind,
        HirExprKind::Binary(BinOp::IntCompare(CompKind::Eq), _, _)
    ));

    let ne = lowerer
        .lower_expr(s(ExprKind::BinOp(
            Box::new(s(ExprKind::BoolLiteral(true))),
            s(ast::BinOp::Ne),
            Box::new(s(ExprKind::BoolLiteral(false))),
        )))
        .unwrap();
    assert_eq!(ne.type_, Type::Bool);
    assert!(matches!(
        ne.kind,
        HirExprKind::Binary(BinOp::IntCompare(CompKind::Ne), _, _)
    ));
}

#[test]
fn short_circuit_and_or() {
    let mut lowerer = HIRLowerer::new();

    let and_expr = lowerer
        .lower_expr(s(ExprKind::BinOp(
            Box::new(s(ExprKind::BoolLiteral(true))),
            s(ast::BinOp::And),
            Box::new(s(ExprKind::BoolLiteral(false))),
        )))
        .unwrap();
    assert_eq!(
        and_expr,
        HirExpr {
            type_: Type::Bool,
            kind: HirExprKind::If {
                cond: Box::new(HirExpr {
                    type_: Type::Bool,
                    kind: HirExprKind::BoolLiteral(true),
                }),
                then: HirBlock {
                    stmts: vec![],
                    tail: Some(Box::new(HirExpr {
                        type_: Type::Bool,
                        kind: HirExprKind::BoolLiteral(false),
                    })),
                },
                else_: HirBlock {
                    stmts: vec![],
                    tail: Some(Box::new(HirExpr {
                        type_: Type::Bool,
                        kind: HirExprKind::BoolLiteral(false),
                    })),
                },
            },
        }
    );

    let or_expr = lowerer
        .lower_expr(s(ExprKind::BinOp(
            Box::new(s(ExprKind::BoolLiteral(false))),
            s(ast::BinOp::Or),
            Box::new(s(ExprKind::BoolLiteral(true))),
        )))
        .unwrap();
    assert_eq!(
        or_expr,
        HirExpr {
            type_: Type::Bool,
            kind: HirExprKind::If {
                cond: Box::new(HirExpr {
                    type_: Type::Bool,
                    kind: HirExprKind::BoolLiteral(false),
                }),
                then: HirBlock {
                    stmts: vec![],
                    tail: Some(Box::new(HirExpr {
                        type_: Type::Bool,
                        kind: HirExprKind::BoolLiteral(true),
                    })),
                },
                else_: HirBlock {
                    stmts: vec![],
                    tail: Some(Box::new(HirExpr {
                        type_: Type::Bool,
                        kind: HirExprKind::BoolLiteral(true),
                    })),
                },
            },
        }
    );
}

#[test]
fn overload_resolution_and_int_to_float_widening() {
    let prog = lower_src(
        r#"func f(x: float) -> float
    return x

func g(x: int) -> int
    return x

func g(x: float) -> float
    return x

func main()
    f(1)
    g(1)
    g(1.5)"#,
    )
    .unwrap();

    let main_stmts = &prog.functions[3].body.stmts;
    assert_eq!(
        main_stmts[0],
        HirStmt::Expr(HirExpr {
            type_: Type::Float,
            kind: HirExprKind::Call(
                FuncId(0),
                vec![HirExpr {
                    type_: Type::Float,
                    kind: HirExprKind::Cast {
                        into: Type::Float,
                        expr: Box::new(HirExpr {
                            type_: Type::Int,
                            kind: HirExprKind::IntLiteral(1),
                        }),
                    },
                }],
            ),
        })
    );
    assert!(matches!(
        main_stmts[1],
        HirStmt::Expr(HirExpr {
            type_: Type::Int,
            kind: HirExprKind::Call(FuncId(1), _),
        })
    ));
    assert!(matches!(
        main_stmts[2],
        HirStmt::Expr(HirExpr {
            type_: Type::Float,
            kind: HirExprKind::Call(FuncId(2), _),
        })
    ));

    let narrowing = lower_src(
        r#"func only_int(x: int) -> int
    return x
func main()
    only_int(1.5)"#,
    );
    assert!(narrowing.is_err());
}

#[test]
fn bif_call_resolution_and_wrong_arity() {
    let prog = lower_src(
        r#"func main()
    println(42)"#,
    )
    .unwrap();

    assert!(matches!(
        prog.functions[0].body.stmts[0],
        HirStmt::Expr(HirExpr {
            type_: Type::Void,
            kind: HirExprKind::BIFCall(ref name, _, _),
        }) if name == "$$3bif7println1iv"
    ));

    assert!(
        lower_src(
            r#"func main()
    println()"#
        )
        .is_err()
    );
}

#[test]
fn compound_assignment_int_and_float() {
    let prog = lower_src(
        r#"func main()
    var x = 10
    x += 1
    x -= 2
    x *= 3
    x /= 4
    var y = 1.5
    y += 0.5
    y -= 0.25
    y *= 2.0
    y /= 4.0"#,
    )
    .unwrap();

    let stmts = &prog.functions[0].body.stmts;
    assert_eq!(
        stmts[1],
        HirStmt::Assign(
            AssignLhs::Local(LocalId(0)),
            HirExpr {
                type_: Type::Int,
                kind: HirExprKind::Binary(
                    BinOp::IntAdd,
                    Box::new(HirExpr {
                        type_: Type::Int,
                        kind: HirExprKind::Local(LocalId(0)),
                    }),
                    Box::new(HirExpr {
                        type_: Type::Int,
                        kind: HirExprKind::IntLiteral(1),
                    }),
                ),
            }
        )
    );
    assert_eq!(
        stmts[2],
        HirStmt::Assign(
            AssignLhs::Local(LocalId(0)),
            HirExpr {
                type_: Type::Int,
                kind: HirExprKind::Binary(
                    BinOp::IntSub,
                    Box::new(HirExpr {
                        type_: Type::Int,
                        kind: HirExprKind::Local(LocalId(0)),
                    }),
                    Box::new(HirExpr {
                        type_: Type::Int,
                        kind: HirExprKind::IntLiteral(2),
                    }),
                ),
            }
        )
    );
    assert_eq!(
        stmts[3],
        HirStmt::Assign(
            AssignLhs::Local(LocalId(0)),
            HirExpr {
                type_: Type::Int,
                kind: HirExprKind::Binary(
                    BinOp::IntMul,
                    Box::new(HirExpr {
                        type_: Type::Int,
                        kind: HirExprKind::Local(LocalId(0)),
                    }),
                    Box::new(HirExpr {
                        type_: Type::Int,
                        kind: HirExprKind::IntLiteral(3),
                    }),
                ),
            }
        )
    );
    assert_eq!(
        stmts[4],
        HirStmt::Assign(
            AssignLhs::Local(LocalId(0)),
            HirExpr {
                type_: Type::Int,
                kind: HirExprKind::Binary(
                    BinOp::IntSDiv,
                    Box::new(HirExpr {
                        type_: Type::Int,
                        kind: HirExprKind::Local(LocalId(0)),
                    }),
                    Box::new(HirExpr {
                        type_: Type::Int,
                        kind: HirExprKind::IntLiteral(4),
                    }),
                ),
            }
        )
    );

    assert_eq!(
        stmts[6],
        HirStmt::Assign(
            AssignLhs::Local(LocalId(1)),
            HirExpr {
                type_: Type::Float,
                kind: HirExprKind::Binary(
                    BinOp::FloatAdd,
                    Box::new(HirExpr {
                        type_: Type::Float,
                        kind: HirExprKind::Local(LocalId(1)),
                    }),
                    Box::new(HirExpr {
                        type_: Type::Float,
                        kind: HirExprKind::FloatLiteral(0.5),
                    }),
                ),
            }
        )
    );
    assert_eq!(
        stmts[7],
        HirStmt::Assign(
            AssignLhs::Local(LocalId(1)),
            HirExpr {
                type_: Type::Float,
                kind: HirExprKind::Binary(
                    BinOp::FloatSub,
                    Box::new(HirExpr {
                        type_: Type::Float,
                        kind: HirExprKind::Local(LocalId(1)),
                    }),
                    Box::new(HirExpr {
                        type_: Type::Float,
                        kind: HirExprKind::FloatLiteral(0.25),
                    }),
                ),
            }
        )
    );
    assert_eq!(
        stmts[8],
        HirStmt::Assign(
            AssignLhs::Local(LocalId(1)),
            HirExpr {
                type_: Type::Float,
                kind: HirExprKind::Binary(
                    BinOp::FloatMul,
                    Box::new(HirExpr {
                        type_: Type::Float,
                        kind: HirExprKind::Local(LocalId(1)),
                    }),
                    Box::new(HirExpr {
                        type_: Type::Float,
                        kind: HirExprKind::FloatLiteral(2.0),
                    }),
                ),
            }
        )
    );
    assert_eq!(
        stmts[9],
        HirStmt::Assign(
            AssignLhs::Local(LocalId(1)),
            HirExpr {
                type_: Type::Float,
                kind: HirExprKind::Binary(
                    BinOp::FloatDiv,
                    Box::new(HirExpr {
                        type_: Type::Float,
                        kind: HirExprKind::Local(LocalId(1)),
                    }),
                    Box::new(HirExpr {
                        type_: Type::Float,
                        kind: HirExprKind::FloatLiteral(4.0),
                    }),
                ),
            }
        )
    );
}

#[test]
fn compound_assignment_string_concat() {
    let prog = lower_src(
        r#"func main()
    var s = "hello"
    s += " world""#,
    )
    .unwrap();

    let HirStmt::Assign(AssignLhs::Local(LocalId(0)), expr) = &prog.functions[0].body.stmts[1]
    else {
        panic!("expected local assignment");
    };
    assert_eq!(expr.type_, Type::String);
    let HirExprKind::BIFCall(name, _, args) = &expr.kind else {
        panic!("expected string concat BIF call");
    };
    assert_eq!(name, "$$3bif12stringConcat2sss");
    assert_eq!(
        args,
        &vec![
            HirExpr {
                type_: Type::String,
                kind: HirExprKind::Local(LocalId(0)),
            },
            HirExpr {
                type_: Type::String,
                kind: HirExprKind::StringLiteral(" world".to_string()),
            },
        ]
    );
}

#[test]
fn compound_assignment_global() {
    let prog = lower_src(
        r#"var g = 10
func main()
    g += 5
    g *= 2"#,
    )
    .unwrap();

    let stmts = &prog.functions[0].body.stmts;
    assert_eq!(
        stmts[0],
        HirStmt::Assign(
            AssignLhs::Global(GlobalId(0)),
            HirExpr {
                type_: Type::Int,
                kind: HirExprKind::Binary(
                    BinOp::IntAdd,
                    Box::new(HirExpr {
                        type_: Type::Int,
                        kind: HirExprKind::Global(GlobalId(0)),
                    }),
                    Box::new(HirExpr {
                        type_: Type::Int,
                        kind: HirExprKind::IntLiteral(5),
                    }),
                ),
            }
        )
    );
    assert_eq!(
        stmts[1],
        HirStmt::Assign(
            AssignLhs::Global(GlobalId(0)),
            HirExpr {
                type_: Type::Int,
                kind: HirExprKind::Binary(
                    BinOp::IntMul,
                    Box::new(HirExpr {
                        type_: Type::Int,
                        kind: HirExprKind::Global(GlobalId(0)),
                    }),
                    Box::new(HirExpr {
                        type_: Type::Int,
                        kind: HirExprKind::IntLiteral(2),
                    }),
                ),
            }
        )
    );
}

#[test]
fn compound_assignment_errors() {
    let undef = s(StmtKind::Assignment(
        "missing".to_string(),
        Some(s(ast::BinOp::Add)),
        s(ExprKind::IntLiteral(1)),
    ));
    let mut lowerer = HIRLowerer::new();
    assert!(lowerer.lower_stmt(undef).is_err());

    let cases = [
        // Type mismatches
        "func main()\n    var x = 1\n    x += true",
        "func main()\n    var x = 1\n    x -= \"a\"",
        "var g: int = 1\nfunc main()\n    g *= \"nope\"",
        // Invalid operators for strings
        "func main()\n    var s = \"a\"\n    s -= \"b\"",
        "func main()\n    var s = \"a\"\n    s *= \"b\"",
        "func main()\n    var s = \"a\"\n    s /= \"b\"",
        // Invalid operators for booleans
        "func main()\n    var b = true\n    b += false",
        "func main()\n    var b = true\n    b -= false",
        "func main()\n    var b = true\n    b *= false",
        "func main()\n    var b = true\n    b /= false",
    ];

    for src in cases {
        assert!(lower_src(src).is_err(), "expected error for:\n{src}");
    }
}
