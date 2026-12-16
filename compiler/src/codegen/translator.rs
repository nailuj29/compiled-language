use cranelift::{
    codegen::ir::{InstBuilder, Value, condcodes::IntCC, types},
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
    has_terminator: bool,
}

impl<'a, 'src> FunctionTranslator<'a, 'src> {
    /// Creates a new FunctionTranslator
    pub fn new(
        builder: FunctionBuilder<'a>,
        module: &'a mut ObjectModule,
        variables: &'a mut ScopedMap<&'src str, Variable>,
        functions: &'a mut ScopedMap<&'src str, DeclaredFunc>,
    ) -> Self {
        Self {
            builder,
            module,
            variables,
            functions,
            has_terminator: false,
        }
    }

    /// Compiles a single statement
    pub fn compile_stmt(&mut self, stmt: &Stmt<'src>) {
        if self.has_terminator {
            return;
        };
        match stmt {
            Stmt::Expr(expr) => {
                let block = self.builder.create_block();
                self.builder.ins().jump(block, &[]);
                self.builder.switch_to_block(block);
                self.builder.seal_block(block);
                self.compile_expr(expr);
            }
            Stmt::Return(expr) => {
                self.has_terminator = true;
                let block = self.builder.create_block();
                self.builder.ins().jump(block, &[]);
                self.builder.switch_to_block(block);
                self.builder.seal_block(block);
                let val = self.compile_expr(expr);
                self.builder.ins().return_(&[val]);
            }
            Stmt::If { cond, then, else_ } => {
                let comp_block = self.builder.create_block();
                let then_block = self.builder.create_block();
                let else_block = self.builder.create_block();
                let end_block = self.builder.create_block();
                self.builder.ins().jump(comp_block, &[]);
                self.builder.switch_to_block(comp_block);
                self.builder.seal_block(comp_block);

                let cond_value = self.compile_expr(cond);
                self.builder
                    .ins()
                    .brif(cond_value, then_block, &[], else_block, &[]);

                self.builder.switch_to_block(then_block);
                self.builder.seal_block(then_block);
                for stmt in then {
                    self.compile_stmt(stmt);
                }

                if !self.has_terminator {
                    self.builder.ins().jump(end_block, &[]);
                } else {
                    self.has_terminator = false;
                }

                self.builder.switch_to_block(else_block);
                self.builder.seal_block(else_block);
                for stmt in else_ {
                    self.compile_stmt(stmt);
                }

                if !self.has_terminator {
                    self.builder.ins().jump(end_block, &[]);
                } else {
                    self.has_terminator = false;
                }

                self.builder.switch_to_block(end_block);
                self.builder.seal_block(end_block);
            }
            Stmt::VarDecl {
                name,
                type_,
                initializer,
            } => {
                let val = self.compile_expr(initializer);

                let typ = match type_ {
                    Some("int") => types::I64,
                    Some("bool") => types::I8,
                    None => self.builder.func.dfg.value_type(val), // TODO: Type-checker outputs a fully-typed AST
                    _ => unreachable!("Parser should not emit unknown tyypes"),
                };

                let var = self.builder.declare_var(typ);
                self.builder.def_var(var, val);
                self.variables.declare_value(name, var);
            }
            Stmt::While { cond, body } => {
                let comp_block = self.builder.create_block();
                let body_block = self.builder.create_block();
                let end_block = self.builder.create_block();
                self.builder.ins().jump(comp_block, &[]);
                self.builder.switch_to_block(comp_block);

                let cond_value = self.compile_expr(cond);
                self.builder
                    .ins()
                    .brif(cond_value, body_block, &[], end_block, &[]);

                self.builder.switch_to_block(body_block);
                self.builder.seal_block(body_block);
                for stmt in body {
                    self.compile_stmt(stmt);
                }

                if !self.has_terminator {
                    self.builder.ins().jump(comp_block, &[]);
                    self.builder.seal_block(comp_block);
                } else {
                    self.has_terminator = false;
                }

                self.builder.switch_to_block(end_block);
                self.builder.seal_block(end_block);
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
                    BinOp::Eq => self.builder.ins().icmp(IntCC::Equal, lhs_value, rhs_value),
                    BinOp::Ne => self
                        .builder
                        .ins()
                        .icmp(IntCC::NotEqual, lhs_value, rhs_value),
                    BinOp::Lt => {
                        self.builder
                            .ins()
                            .icmp(IntCC::SignedLessThan, lhs_value, rhs_value)
                    }
                    BinOp::Le => {
                        self.builder
                            .ins()
                            .icmp(IntCC::SignedLessThanOrEqual, lhs_value, rhs_value)
                    }
                    BinOp::Gt => {
                        self.builder
                            .ins()
                            .icmp(IntCC::SignedGreaterThan, lhs_value, rhs_value)
                    }
                    BinOp::Ge => self.builder.ins().icmp(
                        IntCC::SignedGreaterThanOrEqual,
                        lhs_value,
                        rhs_value,
                    ),
                }
            }
            Expr::UnaryNegate(rhs) => {
                let rhs_value = self.compile_expr(rhs);
                self.builder.ins().ineg(rhs_value)
            }
            Expr::Name(name) => {
                let var = self.variables.get_value(name).unwrap();
                self.builder.use_var(*var)
            }
            // A boolean simply maps to a cranelift 1 or 0 (i8) but is not a number in the code
            Expr::BoolLiteral(val) => self
                .builder
                .ins()
                .iconst(types::I8, if *val { 1 } else { 0 }),
            Expr::Assignment(name, val) => {
                let compiled_val = self.compile_expr(val);
                let var = self.variables.get_value(name).unwrap();
                self.builder.def_var(*var, compiled_val);
                compiled_val
            }
        }
    }
}
