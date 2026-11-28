use std::sync::LazyLock;

use pest::{
    Parser,
    error::Error,
    iterators::{Pair, Pairs},
    pratt_parser::{Assoc, Op, PrattParser},
};
use pest_derive::Parser;

use crate::ast::{BinOp, Expr, Stmt};

mod ast;

static PRATT_PARSER: LazyLock<PrattParser<Rule>> = LazyLock::new(|| {
    use Assoc::*;
    use Rule::*;

    PrattParser::new()
        .op(Op::infix(plus, Left) | Op::infix(minus, Left))
        .op(Op::infix(star, Left) | Op::infix(slash, Left))
        .op(Op::prefix(unary_minus))
});

#[derive(Parser)]
#[grammar = "grammar.pest"]
struct LanguageParser;

fn parse_expr(pairs: Pairs<Rule>) -> Expr {
    PRATT_PARSER
        .map_primary(|primary| match primary.as_rule() {
            Rule::int_literal => Expr::IntLiteral(primary.as_str().parse::<i64>().unwrap()),
            Rule::expr => parse_expr(primary.into_inner()),
            Rule::name => Expr::Name(primary.as_str().to_owned()),
            rule => unreachable!("Expr::parse expected atom, found {:?}", rule),
        })
        .map_infix(|lhs, op, rhs| {
            let op = match op.as_rule() {
                Rule::plus => BinOp::Add,
                Rule::minus => BinOp::Sub,
                Rule::star => BinOp::Mul,
                Rule::slash => BinOp::Div,
                rule => unreachable!("Expr::parse expected infix op, found {:?}", rule),
            };
            Expr::BinOp(Box::new(lhs), op, Box::new(rhs))
        })
        .map_prefix(|op, rhs| match op.as_rule() {
            Rule::unary_minus => Expr::UnaryNegate(Box::new(rhs)),
            rule => unreachable!("Expr::parse expected prefix op, found {:?}", rule),
        })
        .parse(pairs)
}

fn parse_stmt(pair: Pair<Rule>) -> Stmt {
    match pair.as_rule() {
        Rule::expr_stmt => Stmt::ExprStmt(parse_expr(pair.into_inner())),
        Rule::return_stmt => Stmt::ReturnStmt(parse_expr(pair.into_inner())),
        rule => unreachable!("Stmt::parse expected statement, found {:?}", rule),
    }
}

fn parse_func_decl(mut pairs: Pairs<Rule>) -> Stmt {
    let name = pairs.next().unwrap().as_str().to_owned();

    let args_parsed = pairs.next().unwrap();
    let mut args = vec![];
    for arg in args_parsed.into_inner() {
        args.push(arg.as_str().to_owned());
    }

    let body_parsed = pairs.next().unwrap();
    let mut body = vec![];
    for stmt in body_parsed.into_inner() {
        body.push(parse_stmt(stmt));
    }

    Stmt::FunctionDecl { name, args, body }
}

fn parse_decl(pair: Pair<Rule>) -> Stmt {
    match pair.as_rule() {
        Rule::func_decl => parse_func_decl(pair.into_inner()),
        rule => unreachable!("Stmt::parse expected declaration, found {:?}", rule),
    }
}

pub fn parse(source: &str) -> Result<Vec<Stmt>, Error<Rule>> {
    let pairs = LanguageParser::parse(Rule::program, source)?;

    let mut result = vec![];

    for pair in pairs {
        result.push(parse_decl(pair));
    }

    Ok(result)
}

#[cfg(test)]
mod test {
    use super::*;

    fn parse_src_expr(source: &str) -> Result<Expr, Error<Rule>> {
        let mut pairs = LanguageParser::parse(Rule::expr, source)?;

        Ok(parse_expr(pairs.next().unwrap().into_inner()))
    }

    #[test]
    fn test_expr_simple() {
        let parsed = parse_src_expr("2 + 2 * 10").unwrap();
        let expected = Expr::BinOp(
            Box::new(Expr::IntLiteral(2)),
            BinOp::Add,
            Box::new(Expr::BinOp(
                Box::new(Expr::IntLiteral(2)),
                BinOp::Mul,
                Box::new(Expr::IntLiteral(10)),
            )),
        );

        assert_eq!(parsed, expected);
    }

    #[test]
    fn test_expr_parens() {
        let parsed = parse_src_expr("(2 + 2) * 10").unwrap();
        let expected = Expr::BinOp(
            Box::new(Expr::BinOp(
                Box::new(Expr::IntLiteral(2)),
                BinOp::Add,
                Box::new(Expr::IntLiteral(2)),
            )),
            BinOp::Mul,
            Box::new(Expr::IntLiteral(10)),
        );

        assert_eq!(parsed, expected);
    }

    #[test]
    fn test_expr_names() {
        let parsed = parse_src_expr("a + b * c").unwrap();
        let expected = Expr::BinOp(
            Box::new(Expr::Name("a".to_owned())),
            BinOp::Add,
            Box::new(Expr::BinOp(
                Box::new(Expr::Name("b".to_owned())),
                BinOp::Mul,
                Box::new(Expr::Name("c".to_owned())),
            )),
        );

        assert_eq!(parsed, expected);
    }

    #[test]
    fn test_expr_negate() {
        let parsed = parse_src_expr("-(2 + 2)").unwrap();
        let expected = Expr::UnaryNegate(Box::new(Expr::BinOp(
            Box::new(Expr::IntLiteral(2)),
            BinOp::Add,
            Box::new(Expr::IntLiteral(2)),
        )));

        assert_eq!(parsed, expected);
    }

    #[test]
    fn test_func_decl() {
        let parsed = parse(
            r#"func test(a, b)
            2 + 2
            4 + 4"#,
        )
        .unwrap();
        let expected = vec![Stmt::FunctionDecl {
            name: "test".to_owned(),
            args: vec!["a".to_owned(), "b".to_owned()],
            body: vec![
                Stmt::ExprStmt(Expr::BinOp(
                    Box::new(Expr::IntLiteral(2)),
                    BinOp::Add,
                    Box::new(Expr::IntLiteral(2)),
                )),
                Stmt::ExprStmt(Expr::BinOp(
                    Box::new(Expr::IntLiteral(4)),
                    BinOp::Add,
                    Box::new(Expr::IntLiteral(4)),
                )),
            ],
        }];

        assert_eq!(parsed, expected);
    }

    #[test]
    fn test_multiple_func_decl() {
        let parsed = parse(
            r#"func test(a, b)
            2 + 2

func test2(a, b, c)
    4 + 4"#,
        )
        .unwrap();
        let expected = vec![
            Stmt::FunctionDecl {
                name: "test".to_owned(),
                args: vec!["a".to_owned(), "b".to_owned()],
                body: vec![Stmt::ExprStmt(Expr::BinOp(
                    Box::new(Expr::IntLiteral(2)),
                    BinOp::Add,
                    Box::new(Expr::IntLiteral(2)),
                ))],
            },
            Stmt::FunctionDecl {
                name: "test2".to_owned(),
                args: vec!["a".to_owned(), "b".to_owned(), "c".to_owned()],
                body: vec![Stmt::ExprStmt(Expr::BinOp(
                    Box::new(Expr::IntLiteral(4)),
                    BinOp::Add,
                    Box::new(Expr::IntLiteral(4)),
                ))],
            },
        ];

        assert_eq!(parsed, expected);
    }

    #[test]
    fn test_return_stmt() {
        let parsed = parse(
            r#"func add(a, b)
            return a + b"#,
        )
        .unwrap();
        let expected = vec![Stmt::FunctionDecl {
            name: "add".to_owned(),
            args: vec!["a".to_owned(), "b".to_owned()],
            body: vec![Stmt::ReturnStmt(Expr::BinOp(
                Box::new(Expr::Name("a".to_owned())),
                BinOp::Add,
                Box::new(Expr::Name("b".to_owned())),
            ))],
        }];

        assert_eq!(parsed, expected);
    }
}
