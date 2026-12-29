use crate::spans::Spanned;

pub type Expr = Spanned<ExprKind>;

/// An AST node representing a single parsed expression.
#[derive(PartialEq, Debug, Clone)]
pub enum ExprKind {
    /// An integer literal.
    IntLiteral(i64),
    /// A float literal.
    FloatLiteral(f64),
    /// A Boolean literal.
    BoolLiteral(bool),
    /// A string literal.
    StringLiteral(String),
    /// An arbitrary binary expression.
    /// Can contain any binary operator, validity will be checked by the type checker.
    BinOp(Box<Expr>, Spanned<BinOp>, Box<Expr>),
    /// An arbitrary unary expression.
    UnOp(Spanned<UnOp>, Box<Expr>),
    /// A variable usage.
    Name(String),
    /// A function call.
    Call(Box<Expr>, Vec<Expr>),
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
    /// Modulo
    Mod,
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

pub type Stmt = Spanned<StmtKind>;

/// An AST node representing a single parsed statement or declaration.
/// TODO: potentially separate statements and declarations?
#[derive(PartialEq, Debug, Clone)]
pub enum StmtKind {
    /// A statement containing a single expression
    Expr(Expr),
    /// A function declaration
    FunctionDecl {
        name: String,
        return_type: Option<Spanned<String>>,
        args: Vec<String>,
        arg_types: Vec<Spanned<String>>,
        body: Vec<Stmt>,
    },
    VarDecl {
        name: String,
        type_: Option<Spanned<String>>,
        initializer: Expr,
    },
    /// A statement to return an optional expression from a function
    Return(Option<Expr>),
    /// A conditional statement
    If {
        cond: Expr,
        then: Vec<Stmt>,
        else_: Vec<Stmt>,
    },
    /// A while loop
    While { cond: Expr, body: Vec<Stmt> },
    /// A variable assignment
    Assignment(String, Option<Spanned<BinOp>>, Expr),
    /// Exits out of a loop
    Break,
    /// Jumps to the next iteration of a loop
    Continue,
}
