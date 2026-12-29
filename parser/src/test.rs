use super::*;

fn s<T>(node: T) -> Spanned<T> {
    Spanned {
        node,
        span: Span::DUMMY,
    }
}

fn strip_expr_spans(expr: Expr) -> Expr {
    let node = match expr.node {
        ExprKind::BinOp(lhs, op, rhs) => ExprKind::BinOp(
            Box::new(strip_expr_spans(*lhs)),
            s(op.node),
            Box::new(strip_expr_spans(*rhs)),
        ),
        ExprKind::UnOp(op, rhs) => ExprKind::UnOp(s(op.node), Box::new(strip_expr_spans(*rhs))),
        ExprKind::Call(callee, args) => ExprKind::Call(
            Box::new(strip_expr_spans(*callee)),
            args.into_iter().map(strip_expr_spans).collect(),
        ),
        other => other,
    };
    s(node)
}

fn strip_stmt_spans(stmt: Stmt) -> Stmt {
    let node = match stmt.node {
        StmtKind::Expr(expr) => StmtKind::Expr(strip_expr_spans(expr)),
        StmtKind::FunctionDecl {
            name,
            return_type,
            args,
            arg_types,
            body,
        } => StmtKind::FunctionDecl {
            name,
            return_type: return_type.map(|t| s(t.node)),
            args,
            arg_types: arg_types.into_iter().map(|t| s(t.node)).collect(),
            body: body.into_iter().map(strip_stmt_spans).collect(),
        },
        StmtKind::VarDecl {
            name,
            type_,
            initializer,
        } => StmtKind::VarDecl {
            name,
            type_: type_.map(|t| s(t.node)),
            initializer: strip_expr_spans(initializer),
        },
        StmtKind::Return(expr) => StmtKind::Return(expr.map(strip_expr_spans)),
        StmtKind::If { cond, then, else_ } => StmtKind::If {
            cond: strip_expr_spans(cond),
            then: then.into_iter().map(strip_stmt_spans).collect(),
            else_: else_.into_iter().map(strip_stmt_spans).collect(),
        },
        StmtKind::While { cond, body } => StmtKind::While {
            cond: strip_expr_spans(cond),
            body: body.into_iter().map(strip_stmt_spans).collect(),
        },
        StmtKind::Assignment(name, op, rhs) => {
            StmtKind::Assignment(name, op.map(|op| s(op.node)), strip_expr_spans(rhs))
        }
        StmtKind::Break => StmtKind::Break,
        StmtKind::Continue => StmtKind::Continue,
    };
    s(node)
}

fn parse_src_expr(source: &str) -> Result<Expr, Error<Rule>> {
    let mut pairs = LanguageParser::parse(Rule::expr, source)?;

    Ok(parse_expr(pairs.next().unwrap().into_inner()))
}

fn parse_src_expr_unspanned(source: &str) -> Result<Expr, Error<Rule>> {
    parse_src_expr(source).map(strip_expr_spans)
}

fn parse_unspanned(source: &str) -> Result<Vec<Stmt>, Error<Rule>> {
    Ok(parse(source)?.into_iter().map(strip_stmt_spans).collect())
}

#[test]
fn test_expr_simple() {
    let parsed = parse_src_expr_unspanned("2 + 2 * 10").unwrap();
    let expected = s(ExprKind::BinOp(
        Box::new(s(ExprKind::IntLiteral(2))),
        s(BinOp::Add),
        Box::new(s(ExprKind::BinOp(
            Box::new(s(ExprKind::IntLiteral(2))),
            s(BinOp::Mul),
            Box::new(s(ExprKind::IntLiteral(10))),
        ))),
    ));

    assert_eq!(parsed, expected);
}

#[test]
fn test_expr_floats() {
    let parsed = parse_src_expr_unspanned("2.5 + 2.0 * 10.123").unwrap();
    let expected = s(ExprKind::BinOp(
        Box::new(s(ExprKind::FloatLiteral(2.5))),
        s(BinOp::Add),
        Box::new(s(ExprKind::BinOp(
            Box::new(s(ExprKind::FloatLiteral(2.0))),
            s(BinOp::Mul),
            Box::new(s(ExprKind::FloatLiteral(10.123))),
        ))),
    ));

    assert_eq!(parsed, expected);
}

#[test]
fn test_expr_string() {
    let parsed = parse_src_expr_unspanned("\"Hello, world!\"").unwrap();
    let expected = s(ExprKind::StringLiteral("Hello, world!".to_string()));

    assert_eq!(parsed, expected);
}

#[test]
fn test_expr_boolean() {
    // TODO: update this after boolean ops have been added
    let parsed = parse_src_expr_unspanned("true").unwrap();
    let expected = s(ExprKind::BoolLiteral(true));
    assert_eq!(parsed, expected);
}

#[test]
fn test_expr_parens() {
    let parsed = parse_src_expr_unspanned("(2 + 2) * 10").unwrap();
    let expected = s(ExprKind::BinOp(
        Box::new(s(ExprKind::BinOp(
            Box::new(s(ExprKind::IntLiteral(2))),
            s(BinOp::Add),
            Box::new(s(ExprKind::IntLiteral(2))),
        ))),
        s(BinOp::Mul),
        Box::new(s(ExprKind::IntLiteral(10))),
    ));

    assert_eq!(parsed, expected);
}

#[test]
fn test_expr_names() {
    let parsed = parse_src_expr_unspanned("a + b * c").unwrap();
    let expected = s(ExprKind::BinOp(
        Box::new(s(ExprKind::Name("a".to_string()))),
        s(BinOp::Add),
        Box::new(s(ExprKind::BinOp(
            Box::new(s(ExprKind::Name("b".to_string()))),
            s(BinOp::Mul),
            Box::new(s(ExprKind::Name("c".to_string()))),
        ))),
    ));

    assert_eq!(parsed, expected);
}

#[test]
fn test_expr_negate() {
    let parsed = parse_src_expr_unspanned("-(2 + 2)").unwrap();
    let expected = s(ExprKind::UnOp(
        s(UnOp::Negate),
        Box::new(s(ExprKind::BinOp(
            Box::new(s(ExprKind::IntLiteral(2))),
            s(BinOp::Add),
            Box::new(s(ExprKind::IntLiteral(2))),
        ))),
    ));

    assert_eq!(parsed, expected);

    let parsed = parse_src_expr_unspanned("-2 + 2").unwrap();
    let expected = s(ExprKind::BinOp(
        Box::new(s(ExprKind::UnOp(
            s(UnOp::Negate),
            Box::new(s(ExprKind::IntLiteral(2))),
        ))),
        s(BinOp::Add),
        Box::new(s(ExprKind::IntLiteral(2))),
    ));

    assert_eq!(parsed, expected);
}

#[test]
fn test_expr_not() {
    let parsed = parse_src_expr_unspanned("not 2 == 2").unwrap();
    let expected = s(ExprKind::UnOp(
        s(UnOp::Not),
        Box::new(s(ExprKind::BinOp(
            Box::new(s(ExprKind::IntLiteral(2))),
            s(BinOp::Eq),
            Box::new(s(ExprKind::IntLiteral(2))),
        ))),
    ));

    assert_eq!(parsed, expected);
}

#[test]
fn test_expr_call() {
    let parsed = parse_src_expr_unspanned("add(2, 2 + 2)").unwrap();
    let expected = s(ExprKind::Call(
        Box::new(s(ExprKind::Name("add".to_string()))),
        vec![
            s(ExprKind::IntLiteral(2)),
            s(ExprKind::BinOp(
                Box::new(s(ExprKind::IntLiteral(2))),
                s(BinOp::Add),
                Box::new(s(ExprKind::IntLiteral(2))),
            )),
        ],
    ));

    assert_eq!(parsed, expected);
}

#[test]
fn test_func_decl() {
    let parsed = parse_unspanned(
        r#"func test(a: int, b: int)
        2 + 2
        4 + 4"#,
    )
    .unwrap();
    let expected = vec![s(StmtKind::FunctionDecl {
        name: "test".to_string(),
        args: vec!["a".to_string(), "b".to_string()],
        arg_types: vec![s("int".to_string()), s("int".to_string())],
        return_type: None,
        body: vec![
            s(StmtKind::Expr(s(ExprKind::BinOp(
                Box::new(s(ExprKind::IntLiteral(2))),
                s(BinOp::Add),
                Box::new(s(ExprKind::IntLiteral(2))),
            )))),
            s(StmtKind::Expr(s(ExprKind::BinOp(
                Box::new(s(ExprKind::IntLiteral(4))),
                s(BinOp::Add),
                Box::new(s(ExprKind::IntLiteral(4))),
            )))),
        ],
    })];

    assert_eq!(parsed, expected);
}

#[test]
fn test_var_decl() {
    let parsed = parse_unspanned(
        r#"func test()
        var four: int = 2 + 2"#,
    )
    .unwrap();
    let expected = vec![s(StmtKind::FunctionDecl {
        name: "test".to_string(),
        args: vec![],
        arg_types: vec![],
        return_type: None,
        body: vec![s(StmtKind::VarDecl {
            name: "four".to_string(),
            type_: Some(s("int".to_string())),
            initializer: s(ExprKind::BinOp(
                Box::new(s(ExprKind::IntLiteral(2))),
                s(BinOp::Add),
                Box::new(s(ExprKind::IntLiteral(2))),
            )),
        })],
    })];

    assert_eq!(parsed, expected);
}

#[test]
fn test_empty_return() {
    let parsed = parse_unspanned(
        r#"func test()
        return"#,
    )
    .unwrap();
    let expected = vec![s(StmtKind::FunctionDecl {
        name: "test".to_string(),
        args: vec![],
        arg_types: vec![],
        return_type: None,
        body: vec![s(StmtKind::Return(None))],
    })];

    assert_eq!(parsed, expected);
}

#[test]
fn test_var_assign() {
    let parsed = parse_unspanned(
        r#"func test()
        var four: int = 2 + 2
        four = 2 * 2"#,
    )
    .unwrap();
    let expected = vec![s(StmtKind::FunctionDecl {
        name: "test".to_string(),
        args: vec![],
        arg_types: vec![],
        return_type: None,
        body: vec![
            s(StmtKind::VarDecl {
                name: "four".to_string(),
                type_: Some(s("int".to_string())),
                initializer: s(ExprKind::BinOp(
                    Box::new(s(ExprKind::IntLiteral(2))),
                    s(BinOp::Add),
                    Box::new(s(ExprKind::IntLiteral(2))),
                )),
            }),
            s(StmtKind::Assignment(
                "four".to_string(),
                None,
                s(ExprKind::BinOp(
                    Box::new(s(ExprKind::IntLiteral(2))),
                    s(BinOp::Mul),
                    Box::new(s(ExprKind::IntLiteral(2))),
                )),
            )),
        ],
    })];

    assert_eq!(parsed, expected);
}

#[test]
fn test_multiple_func_decl() {
    let parsed = parse_unspanned(
        r#"func test(a: int, b: int)
        2 + 2

func test2(a: int, b: int, c: int) -> int
    4 + 4"#,
    )
    .unwrap();
    let expected = vec![
        s(StmtKind::FunctionDecl {
            name: "test".to_string(),
            return_type: None,
            args: vec!["a".to_string(), "b".to_string()],
            arg_types: vec![s("int".to_string()), s("int".to_string())],
            body: vec![s(StmtKind::Expr(s(ExprKind::BinOp(
                Box::new(s(ExprKind::IntLiteral(2))),
                s(BinOp::Add),
                Box::new(s(ExprKind::IntLiteral(2))),
            ))))],
        }),
        s(StmtKind::FunctionDecl {
            name: "test2".to_string(),
            return_type: Some(s("int".to_string())),
            args: vec!["a".to_string(), "b".to_string(), "c".to_string()],
            arg_types: vec![
                s("int".to_string()),
                s("int".to_string()),
                s("int".to_string()),
            ],
            body: vec![s(StmtKind::Expr(s(ExprKind::BinOp(
                Box::new(s(ExprKind::IntLiteral(4))),
                s(BinOp::Add),
                Box::new(s(ExprKind::IntLiteral(4))),
            ))))],
        }),
    ];

    assert_eq!(parsed, expected);
}

#[test]
fn test_return_stmt() {
    let parsed = parse_unspanned(
        r#"func add(a: int, b: int) -> int
        return a + b"#,
    )
    .unwrap();
    let expected = vec![s(StmtKind::FunctionDecl {
        name: "add".to_string(),
        return_type: Some(s("int".to_string())),
        args: vec!["a".to_string(), "b".to_string()],
        arg_types: vec![s("int".to_string()), s("int".to_string())],
        body: vec![s(StmtKind::Return(Some(s(ExprKind::BinOp(
            Box::new(s(ExprKind::Name("a".to_string()))),
            s(BinOp::Add),
            Box::new(s(ExprKind::Name("b".to_string()))),
        )))))],
    })];

    assert_eq!(parsed, expected);
}

#[test]
fn test_if_stmt() {
    let parsed = parse_unspanned(
        r#"func max(a: int, b: int) -> int
        if a > b
            return a
        else
            return b"#,
    )
    .unwrap();
    let expected = vec![s(StmtKind::FunctionDecl {
        name: "max".to_string(),
        return_type: Some(s("int".to_string())),
        args: vec!["a".to_string(), "b".to_string()],
        arg_types: vec![s("int".to_string()), s("int".to_string())],
        body: vec![s(StmtKind::If {
            cond: s(ExprKind::BinOp(
                Box::new(s(ExprKind::Name("a".to_string()))),
                s(BinOp::Gt),
                Box::new(s(ExprKind::Name("b".to_string()))),
            )),
            then: vec![s(StmtKind::Return(Some(s(ExprKind::Name(
                "a".to_string(),
            )))))],
            else_: vec![s(StmtKind::Return(Some(s(ExprKind::Name(
                "b".to_string(),
            )))))],
        })],
    })];

    assert_eq!(parsed, expected);
}

#[test]
fn test_while_loop() {
    let parsed = parse_unspanned(
        r#"func loop()
        var count = 0
        while count < 10
            count = count + 1"#,
    )
    .unwrap();
    let expected = vec![s(StmtKind::FunctionDecl {
        name: "loop".to_string(),
        return_type: None,
        args: vec![],
        arg_types: vec![],
        body: vec![
            s(StmtKind::VarDecl {
                name: "count".to_string(),
                type_: None,
                initializer: s(ExprKind::IntLiteral(0)),
            }),
            s(StmtKind::While {
                cond: s(ExprKind::BinOp(
                    Box::new(s(ExprKind::Name("count".to_string()))),
                    s(BinOp::Lt),
                    Box::new(s(ExprKind::IntLiteral(10))),
                )),
                body: vec![s(StmtKind::Assignment(
                    "count".to_string(),
                    None,
                    s(ExprKind::BinOp(
                        Box::new(s(ExprKind::Name("count".to_string()))),
                        s(BinOp::Add),
                        Box::new(s(ExprKind::IntLiteral(1))),
                    )),
                ))],
            }),
        ],
    })];

    assert_eq!(parsed, expected);
}

#[test]
fn test_comments() {
    let parsed = parse_unspanned(
        r#"# top-level comment
func test(a: int) -> int # func header comment
    # comment at start of block
    var s = "not # a comment" # trailing comment on var
    while a > 0 # trailing comment on while
        # comment inside while
        if a == 1 # trailing comment on if
            break # trailing comment on break
        # comment before else
        else # trailing comment on else
            continue # trailing comment on continue
    return a # trailing comment at EOF"#,
    )
    .unwrap();

    let expected = vec![s(StmtKind::FunctionDecl {
        name: "test".to_string(),
        return_type: Some(s("int".to_string())),
        args: vec!["a".to_string()],
        arg_types: vec![s("int".to_string())],
        body: vec![
            s(StmtKind::VarDecl {
                name: "s".to_string(),
                type_: None,
                initializer: s(ExprKind::StringLiteral("not # a comment".to_string())),
            }),
            s(StmtKind::While {
                cond: s(ExprKind::BinOp(
                    Box::new(s(ExprKind::Name("a".to_string()))),
                    s(BinOp::Gt),
                    Box::new(s(ExprKind::IntLiteral(0))),
                )),
                body: vec![s(StmtKind::If {
                    cond: s(ExprKind::BinOp(
                        Box::new(s(ExprKind::Name("a".to_string()))),
                        s(BinOp::Eq),
                        Box::new(s(ExprKind::IntLiteral(1))),
                    )),
                    then: vec![s(StmtKind::Break)],
                    else_: vec![s(StmtKind::Continue)],
                })],
            }),
            s(StmtKind::Return(Some(s(ExprKind::Name("a".to_string()))))),
        ],
    })];

    assert_eq!(parsed, expected);
}

#[test]
fn test_expr_spans() {
    let src = "add(-2, 3 * 10)";
    let expr = parse_src_expr(src).unwrap();
    assert_eq!(&src[expr.span.start..expr.span.end], "add(-2, 3 * 10)");

    let ExprKind::Call(callee, args) = expr.node else {
        panic!("expected call");
    };
    assert_eq!(&src[callee.span.start..callee.span.end], "add");
    assert_eq!(&src[args[0].span.start..args[0].span.end], "-2");
    assert_eq!(&src[args[1].span.start..args[1].span.end], "3 * 10");

    let ExprKind::UnOp(op, rhs) = &args[0].node else {
        panic!("expected unary op");
    };
    assert_eq!(&src[op.span.start..op.span.end], "-");
    assert_eq!(&src[rhs.span.start..rhs.span.end], "2");

    let ExprKind::BinOp(lhs, op, rhs) = &args[1].node else {
        panic!("expected binary op");
    };
    assert_eq!(&src[lhs.span.start..lhs.span.end], "3");
    assert_eq!(&src[op.span.start..op.span.end], "*");
    assert_eq!(&src[rhs.span.start..rhs.span.end], "10");
}

#[test]
fn test_stmt_spans() {
    let src = r#"func f()
    var x = 1 + 2
    return x"#;
    let stmts = parse(src).unwrap();
    assert_eq!(&src[stmts[0].span.start..stmts[0].span.end], src);

    let StmtKind::FunctionDecl { body, .. } = &stmts[0].node else {
        panic!("expected function decl");
    };
    assert_eq!(&src[body[0].span.start..body[0].span.end], "var x = 1 + 2");
    assert_eq!(&src[body[1].span.start..body[1].span.end], "return x");
}

#[test]
fn test_compound_assign() {
    let parsed = parse_unspanned(
        r#"func test()
    var x = 10
    x += 1 + 2
    x -= 3
    x *= 4
    x /= 2"#,
    )
    .unwrap();
    let expected = vec![s(StmtKind::FunctionDecl {
        name: "test".to_string(),
        args: vec![],
        arg_types: vec![],
        return_type: None,
        body: vec![
            s(StmtKind::VarDecl {
                name: "x".to_string(),
                type_: None,
                initializer: s(ExprKind::IntLiteral(10)),
            }),
            s(StmtKind::Assignment(
                "x".to_string(),
                Some(s(BinOp::Add)),
                s(ExprKind::BinOp(
                    Box::new(s(ExprKind::IntLiteral(1))),
                    s(BinOp::Add),
                    Box::new(s(ExprKind::IntLiteral(2))),
                )),
            )),
            s(StmtKind::Assignment(
                "x".to_string(),
                Some(s(BinOp::Sub)),
                s(ExprKind::IntLiteral(3)),
            )),
            s(StmtKind::Assignment(
                "x".to_string(),
                Some(s(BinOp::Mul)),
                s(ExprKind::IntLiteral(4)),
            )),
            s(StmtKind::Assignment(
                "x".to_string(),
                Some(s(BinOp::Div)),
                s(ExprKind::IntLiteral(2)),
            )),
        ],
    })];

    assert_eq!(parsed, expected);
}

#[test]
fn test_compound_assign_spans() {
    let src = r#"func f()
    x += 1
    x -= 2
    x *= 3
    x /= 4"#;
    let stmts = parse(src).unwrap();
    let StmtKind::FunctionDecl { body, .. } = &stmts[0].node else {
        panic!("expected function decl");
    };

    let expected = [
        ("x += 1", "+=", "1"),
        ("x -= 2", "-=", "2"),
        ("x *= 3", "*=", "3"),
        ("x /= 4", "/=", "4"),
    ];

    for (stmt, (stmt_str, op_str, rhs_str)) in body.iter().zip(expected) {
        assert_eq!(&src[stmt.span.start..stmt.span.end], stmt_str);
        let StmtKind::Assignment(_, Some(op), rhs) = &stmt.node else {
            panic!("expected compound assignment");
        };
        assert_eq!(&src[op.span.start..op.span.end], op_str);
        assert_eq!(&src[rhs.span.start..rhs.span.end], rhs_str);
    }
}
