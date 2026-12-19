use cranelift::codegen::ir;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct LocalId(pub usize);
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FuncId(pub usize);
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GlobalId(pub usize);

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Decl {
    Func(Function),
    Global(Global),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Global {
    pub sym_name: String,
    pub id: GlobalId,
    pub initializer: HirExpr,
    pub type_: Type,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Function {
    pub id: FuncId,
    pub name: String,
    pub params: Vec<LocalId>,
    pub return_type: Type,
    pub locals: Vec<Local>,
    pub body: HirBlock,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Local {
    pub type_: Type,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HirBlock {
    pub stmts: Vec<HirStmt>,
    pub tail: Option<Box<HirExpr>>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HirStmt {
    Expr(HirExpr),
    Return(Option<HirExpr>),
    Assign(AssignLhs, HirExpr),
    Loop(HirBlock),
    Break,
    Continue,
}

/// A type the type checker can return
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    /// A 64-bit integer
    Int,
    /// A boolean
    Bool,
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
            _ => unreachable!("Parser should not emit this"),
        }
    }
}

impl Into<Option<ir::Type>> for Type {
    fn into(self) -> Option<ir::Type> {
        match self {
            Type::Int => Some(ir::types::I64),
            Type::Bool => Some(ir::types::I8),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HirExpr {
    pub type_: Type,
    pub kind: HirExprKind,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HirExprKind {
    IntLiteral(i64),
    BoolLiteral(bool),
    Local(LocalId),
    Global(GlobalId),
    Binary(BinOp, Box<HirExpr>, Box<HirExpr>),
    Unary(UnOp, Box<HirExpr>),
    If {
        cond: Box<HirExpr>,
        then: HirBlock,
        else_: HirBlock,
    },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BinOp {
    IntAdd,
    IntSub,
    IntMul,
    IntSDiv,
    IntCompare(IntCompKind),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum IntCompKind {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum UnOp {
    IntNegate,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AssignLhs {
    Local(LocalId),
    Global(GlobalId),
}
