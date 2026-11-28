/// An AST node representing a single parsed expression.
#[derive(Eq, PartialEq, Debug, Clone)]
pub enum Expr {
    /// An integer literal.
    IntLiteral(i64),
    /// An arbitrary binary expression.
    /// Can contain any binary operator, validity will be checked by the type checker.
    BinOp(Box<Expr>, BinOp, Box<Expr>),
    /// The unary negation expression
    /// TODO: generalize this for more unary operators (i.e. boolean negation)
    UnaryNegate(Box<Expr>),
    /// A variable usage.
    Name(String),
}

/// An arbitrary binary operation.
#[derive(Eq, PartialEq, Debug, Clone)]
pub enum BinOp {
    /// Addition
    Add,
    /// Subtraction
    Sub,
    /// Multiplication
    Mul,
    /// Division
    Div,
}

/// An AST node representing a single parsed statement or declaration.
/// TODO: potentially separate statements and declarations?
#[derive(Eq, PartialEq, Debug, Clone)]
pub enum Stmt {
    /// A statement containing a single expression
    ExprStmt(Expr),
    /// A function declaration
    FunctionDecl {
        name: String,
        return_type: Option<String>,
        args: Vec<String>,
        arg_types: Vec<String>,
        body: Vec<Stmt>,
    },
    /// A statement to return an expression from a function
    ReturnStmt(Expr),
}
