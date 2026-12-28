use crate::spans::Spanned;

pub type Expr<'src> = Spanned<ExprKind<'src>>;

/// An AST node representing a single parsed expression.
#[derive(PartialEq, Debug, Clone)]
pub enum ExprKind<'src> {
    /// An integer literal.
    IntLiteral(i64),
    /// A float literal.
    FloatLiteral(f64),
    /// A Boolean literal.
    BoolLiteral(bool),
    /// A string literal.
    StringLiteral(&'src str),
    /// An arbitrary binary expression.
    /// Can contain any binary operator, validity will be checked by the type checker.
    BinOp(Box<Expr<'src>>, Spanned<BinOp>, Box<Expr<'src>>),
    /// An arbitrary unary expression.
    UnOp(Spanned<UnOp>, Box<Expr<'src>>),
    /// A variable usage.
    Name(&'src str),
    /// A function call.
    Call(Box<Expr<'src>>, Vec<Expr<'src>>),
}

/// An arbitrary unary operation.
#[derive(Eq, PartialEq, Debug, Clone)]
pub enum UnOp {
    Negate,
    Not,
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
    /// Less than or equal
    Le,
    /// Less than
    Lt,
    /// Greater than or equal
    Ge,
    /// Greater than
    Gt,
    /// Equal to
    Eq,
    /// Not equal to
    Ne,
    /// Boolean AND
    And,
    /// Boolean OR
    Or,
}

pub type Stmt<'src> = Spanned<StmtKind<'src>>;

/// An AST node representing a single parsed statement or declaration.
/// TODO: potentially separate statements and declarations?
#[derive(PartialEq, Debug, Clone)]
pub enum StmtKind<'src> {
    /// A statement containing a single expression
    Expr(Expr<'src>),
    /// A function declaration
    FunctionDecl {
        name: &'src str,
        return_type: Option<&'src str>,
        args: Vec<&'src str>,
        arg_types: Vec<&'src str>,
        body: Vec<Stmt<'src>>,
    },
    VarDecl {
        name: &'src str,
        type_: Option<&'src str>,
        initializer: Expr<'src>,
    },
    /// A statement to return an optional expression from a function
    Return(Option<Expr<'src>>),
    /// A conditional statement
    If {
        cond: Expr<'src>,
        then: Vec<Stmt<'src>>,
        else_: Vec<Stmt<'src>>,
    },
    /// A while loop
    While {
        cond: Expr<'src>,
        body: Vec<Stmt<'src>>,
    },
    /// A variable assignment
    Assignment(&'src str, Expr<'src>),
    /// Exits out of a loop
    Break,
    /// Jumps to the next iteration of a loop
    Continue,
}
