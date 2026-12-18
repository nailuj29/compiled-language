use cranelift::{
    codegen::ir::{Signature, Type},
    frontend::Variable,
};
use cranelift_module::{DataId, FuncId};

/// Metadata for a declared function allowing for its definition to be compiled later
pub struct DeclaredFunc {
    pub id: FuncId,
    pub sig: Signature,
}

pub enum DeclaredVariable {
    Local(Variable),
    Global(DataId, Type),
}
