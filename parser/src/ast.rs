/// An AST node representing a single parsed expression.
#[derive(Eq, PartialEq, Debug, Clone)]
pub enum Expr<'a> {
    /// An integer literal.
    IntLiteral(i64),
    /// An arbitrary binary expression.
    /// Can contain any binary operator, validity will be checked by the type checker.
    BinOp(Box<Expr<'a>>, BinOp, Box<Expr<'a>>),
    /// The unary negation expression
    /// TODO: generalize this for more unary operators (i.e. boolean negation)
    UnaryNegate(Box<Expr<'a>>),
    /// A variable usage.
    Name(&'a str),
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
pub enum Stmt<'a> {
    /// A statement containing a single expression
    ExprStmt(Expr<'a>),
    /// A function declaration
    FunctionDecl {
        name: &'a str,
        return_type: Option<&'a str>,
        args: Vec<&'a str>,
        arg_types: Vec<&'a str>,
        body: Vec<Stmt<'a>>,
    },
    /// A statement to return an expression from a function
    ReturnStmt(Expr<'a>),
}
