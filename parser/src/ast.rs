/// An AST node representing a single parsed expression.
#[derive(Eq, PartialEq, Debug, Clone)]
pub enum Expr<'src> {
    /// An integer literal.
    IntLiteral(i64),
    /// An arbitrary binary expression.
    /// Can contain any binary operator, validity will be checked by the type checker.
    BinOp(Box<Expr<'src>>, BinOp, Box<Expr<'src>>),
    /// The unary negation expression
    /// TODO: generalize this for more unary operators (i.e. boolean negation)
    UnaryNegate(Box<Expr<'src>>),
    /// A variable usage.
    Name(&'src str),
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
pub enum Stmt<'src> {
    /// A statement containing a single expression
    ExprStmt(Expr<'src>),
    /// A function declaration
    FunctionDecl {
        name: &'src str,
        return_type: Option<&'src str>,
        args: Vec<&'src str>,
        arg_types: Vec<&'src str>,
        body: Vec<Stmt<'src>>,
    },
    /// A statement to return an expression from a function
    ReturnStmt(Expr<'src>),
}
