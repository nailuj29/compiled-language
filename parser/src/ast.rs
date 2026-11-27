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

#[derive(Eq, PartialEq, Debug)]
pub enum Stmt {
    ExprStmt(Expr),
    FunctionDecl {
        name: String,
        args: Vec<String>,
        body: Vec<Stmt>,
    },
}
