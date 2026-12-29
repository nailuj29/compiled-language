use std::hash::Hash;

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
#[derive(Clone, PartialEq, Debug)]
pub enum Decl {
    Func(Function),
    Global(Global),
}

/// Metadata for an initialized global variable.
#[derive(Clone, PartialEq, Debug)]
pub struct Global {
    pub sym_name: String,
    pub id: GlobalId,
    pub initializer: HirExpr,
    pub type_: Type,
}

/// Metadata for a declared function.
#[derive(Clone, PartialEq, Debug)]
pub struct Function {
    pub id: FuncId,
    pub name: String,
    pub params: Vec<LocalId>,
    pub return_type: Type,
    pub locals: Vec<Local>,
    pub body: HirBlock,
}

/// A lowered program consisting of all defined globals and all defined functions
#[derive(Clone, PartialEq, Debug)]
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

impl FuncSig {
    pub fn mangled(&self) -> String {
        let mut mangled = String::with_capacity(64);

        mangled.push_str(self.param_types.len().to_string().as_str());

        for param in self.param_types.clone() {
            mangled.push(match param {
                Type::Bool => 'b',
                Type::Float => 'f',
                Type::Int => 'i',
                Type::String => 's',
                _ => unreachable!("Illegal parameter type"),
            });
        }

        mangled.push(match self.return_type.clone().unwrap_or(Type::Void) {
            Type::Bool => 'b',
            Type::Float => 'f',
            Type::Int => 'i',
            Type::String => 's',
            Type::Void => 'v',
            _ => unreachable!("Illegal return type"),
        });

        mangled
    }

    pub fn param_similarity(&self, other: Self) -> u64 {
        if self.param_types.len() != other.param_types.len() {
            return 0;
        }

        if *self.param_types == other.param_types {
            return u64::MAX;
        }

        let mut sim = 0;

        for (param, arg) in self.param_types.iter().zip(other.param_types) {
            if *param == arg {
                sim += 10;
            } else if *param == Type::Float && arg == Type::Int {
                sim += 5;
            } else {
                return 0;
            }
        }

        sim
    }
}

impl Hash for FuncSig {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        let mangled = self.mangled();
        mangled.hash(state);
    }
}

/// Metadata for a local variable within a function.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Local {
    pub type_: Type,
}

/// A block of HIR instructions. May or may not return a value.
#[derive(Clone, PartialEq, Debug)]
pub struct HirBlock {
    pub stmts: Vec<HirStmt>,
    pub tail: Option<Box<HirExpr>>,
}

/// A single HIR statement.
#[derive(Clone, PartialEq, Debug)]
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
    /// A 64-bit floating point number
    Float,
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
            "float" => Type::Float,
            "string" => Type::String,
            _ => unreachable!("Parser should not emit this"),
        }
    }
}

impl From<String> for Type {
    fn from(value: String) -> Self {
        Self::from(value.as_str())
    }
}

impl From<&String> for Type {
    fn from(value: &String) -> Self {
        Self::from(value.as_str())
    }
}

impl Into<Option<ir::Type>> for Type {
    fn into(self) -> Option<ir::Type> {
        match self {
            Type::Int => Some(ir::types::I64),
            Type::Bool => Some(ir::types::I8),
            Type::Float => Some(ir::types::F64),
            Type::String => Some(ir::types::I64), // TODO: figure out a way to handle this (and other pointers) as a special case
            _ => None,
        }
    }
}

/// A (typed) HIR expression.
#[derive(Clone, PartialEq, Debug)]
pub struct HirExpr {
    pub type_: Type,
    pub kind: HirExprKind,
}

/// The kind of HIR expression.
#[derive(Clone, PartialEq, Debug)]
pub enum HirExprKind {
    IntLiteral(i64),
    FloatLiteral(f64),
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
    Cast {
        into: Type,
        expr: Box<HirExpr>,
    },
}

/// The specific binary operation
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BinOp {
    IntAdd,
    IntSub,
    IntMul,
    IntSDiv,
    IntMod,
    IntCompare(CompKind),
    FloatAdd,
    FloatSub,
    FloatMul,
    FloatDiv,
    FloatCompare(CompKind),
}

/// A specific type of integer comparison
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CompKind {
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
    FloatNegate,
    BoolNot,
}

/// A valid left-hand-side of the assign statement
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AssignLhs {
    Local(LocalId),
    Global(GlobalId),
}
