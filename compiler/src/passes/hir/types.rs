use cranelift::codegen::ir::{self, Signature};

/// The ID of a local variable used in a function.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct LocalId(pub usize);
/// The ID of a function.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FuncId(pub usize);
/// The ID of a global variable.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GlobalId(pub usize);

/// A global, top-level declaration.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Decl {
    Func(Function),
    Global(Global),
}

/// Metadata for an initialized global variable.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Global {
    pub sym_name: String,
    pub id: GlobalId,
    pub initializer: HirExpr,
    pub type_: Type,
}

/// Metadata for a declared function.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Function {
    pub id: FuncId,
    pub name: String,
    pub params: Vec<LocalId>,
    pub return_type: Type,
    pub locals: Vec<Local>,
    pub body: HirBlock,
}

/// A lowered program consisting of all defined globals and all defined functions
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Program {
    pub globals: Vec<Global>,
    pub functions: Vec<Function>,
}

/// The signature of a function
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FuncSig {
    pub param_types: Vec<Type>,
    pub return_type: Option<Type>,
}

/// Metadata for a local variable within a function.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Local {
    pub type_: Type,
}

/// A block of HIR instructions. May or may not return a value.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HirBlock {
    pub stmts: Vec<HirStmt>,
    pub tail: Option<Box<HirExpr>>,
}

/// A single HIR statement.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HirStmt {
    Expr(HirExpr),
    Return(Option<HirExpr>),
    Assign(AssignLhs, HirExpr),
    Loop(HirBlock),
    Break,
    Continue,
}

/// A type the HIR lowerer can emit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    /// A 64-bit integer
    Int,
    /// A boolean
    Bool,
    /// A string
    String,
    /// A function
    Function(Vec<Type>, Option<Box<Type>>),
    /// The absence of a value
    Void,
}

impl From<&str> for Type {
    fn from(value: &str) -> Self {
        match value {
            "int" => Type::Int,
            "bool" => Type::Bool,
            "string" => Type::String,
            _ => unreachable!("Parser should not emit this"),
        }
    }
}

impl Into<Option<ir::Type>> for Type {
    fn into(self) -> Option<ir::Type> {
        match self {
            Type::Int => Some(ir::types::I64),
            Type::Bool => Some(ir::types::I8),
            Type::String => Some(ir::types::I64), // TODO: figure out a way to handle this (and other pointers) as a special case
            _ => None,
        }
    }
}

/// A (typed) HIR expression.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HirExpr {
    pub type_: Type,
    pub kind: HirExprKind,
}

/// The kind of HIR expression.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HirExprKind {
    IntLiteral(i64),
    BoolLiteral(bool),
    StringLiteral(String),
    Local(LocalId),
    Global(GlobalId),
    Binary(BinOp, Box<HirExpr>, Box<HirExpr>),
    Unary(UnOp, Box<HirExpr>),
    If {
        cond: Box<HirExpr>,
        then: HirBlock,
        else_: HirBlock,
    },
    Call(FuncId, Vec<HirExpr>),
    BIFCall(String, Signature, Vec<HirExpr>),
}

/// The specific binary operation
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BinOp {
    IntAdd,
    IntSub,
    IntMul,
    IntSDiv,
    IntCompare(IntCompKind),
}

/// A specific type of integer comparison
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum IntCompKind {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

/// The kind of unary operation
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum UnOp {
    IntNegate,
    BoolNot,
}

/// A valid left-hand-side of the assign statement
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AssignLhs {
    Local(LocalId),
    Global(GlobalId),
}
