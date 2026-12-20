use cranelift::codegen::ir::Signature;
use cranelift_module::FuncId;

/// Metadata for a declared function allowing for its definition to be compiled later
#[derive(Clone, Debug)]
pub struct DeclaredFunc {
    pub id: FuncId,
    pub sig: Signature,
}
