mod passes;
mod scoping;

pub use passes::cranelift::Compiler;
pub use passes::hir::lowering::HIRLowerer;
