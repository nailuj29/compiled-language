#[derive(Eq, PartialEq, Debug)]
pub enum Expr {
    IntLiteral(i64),
    BinOp(Box<Expr>, BinOp, Box<Expr>),
    UnaryNegate(Box<Expr>),
}

#[derive(Eq, PartialEq, Debug)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
}
