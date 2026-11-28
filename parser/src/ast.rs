#[derive(Eq, PartialEq, Debug, Clone)]
pub enum Expr {
    IntLiteral(i64),
    BinOp(Box<Expr>, BinOp, Box<Expr>),
    UnaryNegate(Box<Expr>),
    Name(String),
}

#[derive(Eq, PartialEq, Debug, Clone)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Eq, PartialEq, Debug, Clone)]
pub enum Stmt {
    ExprStmt(Expr),
    FunctionDecl {
        name: String,
        args: Vec<String>,
        body: Vec<Stmt>,
    },
    ReturnStmt(Expr),
}
