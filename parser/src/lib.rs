use std::sync::LazyLock;

use pest::{
    Parser,
    error::Error,
    iterators::Pairs,
    pratt_parser::{Assoc, Op, PrattParser},
};
use pest_derive::Parser;

use crate::ast::{BinOp, Expr};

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

pub fn parse(source: &str) -> Result<Vec<Expr>, Error<Rule>> {
    let pairs = LanguageParser::parse(Rule::program, source)?;

    let mut result = vec![];

    for pair in pairs {
        result.push(parse_expr(pair.into_inner()));
    }

    Ok(result)
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_expr_simple() {
        let parsed = parse("2 + 2 * 10").unwrap();
        let expected = Expr::BinOp(
            Box::new(Expr::IntLiteral(2)),
            BinOp::Add,
            Box::new(Expr::BinOp(
                Box::new(Expr::IntLiteral(2)),
                BinOp::Mul,
                Box::new(Expr::IntLiteral(10)),
            )),
        );

        assert_eq!(parsed[0], expected);
    }

    #[test]
    fn test_expr_parens() {
        let parsed = parse("(2 + 2) * 10").unwrap();
        let expected = Expr::BinOp(
            Box::new(Expr::BinOp(
                Box::new(Expr::IntLiteral(2)),
                BinOp::Add,
                Box::new(Expr::IntLiteral(2)),
            )),
            BinOp::Mul,
            Box::new(Expr::IntLiteral(10)),
        );

        assert_eq!(parsed[0], expected);
    }

    #[test]
    fn test_expr_negate() {
        let parsed = parse("-(2 + 2)").unwrap();
        let expected = Expr::UnaryNegate(Box::new(Expr::BinOp(
            Box::new(Expr::IntLiteral(2)),
            BinOp::Add,
            Box::new(Expr::IntLiteral(2)),
        )));

        assert_eq!(parsed[0], expected);
    }
}
