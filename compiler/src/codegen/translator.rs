use cranelift::{
    codegen::ir::{InstBuilder, Value, types},
    frontend::{FunctionBuilder, Variable},
    object::ObjectModule,
};
use parser::ast::{BinOp, Expr, Stmt};

use crate::{codegen::declarations::DeclaredFunc, scoping::ScopedMap};

/// A utility struct to compile a single function, temporarily taking ownership of the Compiler's fields
pub struct FunctionTranslator<'a, 'src> {
    pub builder: FunctionBuilder<'a>,
    pub module: &'a mut ObjectModule,
    pub variables: &'a mut ScopedMap<&'src str, Variable>,
    #[allow(dead_code)]
    pub functions: &'a mut ScopedMap<&'src str, DeclaredFunc>,
}

impl<'a, 'src> FunctionTranslator<'a, 'src> {
    /// Compiles a single statement
    pub fn compile_stmt(&mut self, stmt: &Stmt<'src>) {
        match stmt {
            Stmt::ExprStmt(expr) => {
                let block = self.builder.create_block();
                self.builder.ins().jump(block, &[]);
                self.builder.switch_to_block(block);
                self.builder.seal_block(block);
                self.compile_expr(expr);
            }
            Stmt::ReturnStmt(expr) => {
                let block = self.builder.create_block();
                self.builder.ins().jump(block, &[]);
                self.builder.switch_to_block(block);
                self.builder.seal_block(block);
                let val = self.compile_expr(expr);
                self.builder.ins().return_(&[val]);
            }
            _ => panic!("Not supported in this scope."),
        }
    }

    /// Compiles a single expression
    fn compile_expr(&mut self, expr: &Expr<'src>) -> Value {
        match expr {
            Expr::IntLiteral(lit) => self.builder.ins().iconst(types::I64, *lit),
            Expr::BinOp(lhs, op, rhs) => {
                let lhs_value = self.compile_expr(lhs);
                let rhs_value = self.compile_expr(rhs);

                match op {
                    BinOp::Add => self.builder.ins().iadd(lhs_value, rhs_value),
                    BinOp::Sub => self.builder.ins().isub(lhs_value, rhs_value),
                    BinOp::Mul => self.builder.ins().imul(lhs_value, rhs_value),
                    BinOp::Div => self.builder.ins().udiv(lhs_value, rhs_value),
                }
            }
            Expr::UnaryNegate(rhs) => {
                let rhs_value = self.compile_expr(rhs);
                self.builder.ins().ineg(rhs_value)
            }
            Expr::Name(name) => {
                // TODO: Error handling
                let var = self.variables.get_value(name).unwrap();
                self.builder.use_var(*var)
            }
        }
    }
}
