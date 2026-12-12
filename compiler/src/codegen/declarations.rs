use cranelift::codegen::ir::Signature;
use cranelift_module::FuncId;

pub struct DeclaredFunc {
    pub id: FuncId,
    pub sig: Signature,
}
