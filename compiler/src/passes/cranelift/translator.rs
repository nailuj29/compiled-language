use std::collections::HashMap;

use cranelift::{
    codegen::ir::{GlobalValue, InstBuilder, MemFlagsData, Value, condcodes::IntCC, types},
    frontend::FunctionBuilder,
    object::ObjectModule,
};
use cranelift_module::{DataId, Module};
use parser::ast::{BinOp, Expr, Stmt};

use crate::{
    passes::cranelift::declarations::{DeclaredFunc, DeclaredVariable},
    scoping::ScopedMap,
};

/// A utility struct to compile a single function, temporarily taking ownership of the Compiler's fields
pub struct FunctionTranslator<'a, 'src> {
    pub builder: FunctionBuilder<'a>,
    pub module: &'a mut ObjectModule,
    pub variables: &'a mut ScopedMap<&'src str, DeclaredVariable>,
    #[allow(dead_code)]
    pub functions: &'a mut ScopedMap<&'src str, DeclaredFunc>,
    has_terminator: bool,
    declared_data_ids: HashMap<DataId, GlobalValue>,
}

impl<'a, 'src> FunctionTranslator<'a, 'src> {
    /// Creates a new FunctionTranslator
    pub fn new(
        builder: FunctionBuilder<'a>,
        module: &'a mut ObjectModule,
        variables: &'a mut ScopedMap<&'src str, DeclaredVariable>,
        functions: &'a mut ScopedMap<&'src str, DeclaredFunc>,
    ) -> Self {
        Self {
            builder,
            module,
            variables,
            functions,
            has_terminator: false,
            declared_data_ids: HashMap::new(),
        }
    }

    /// Compiles a single statement
    pub fn compile_stmt(&mut self, stmt: &Stmt<'src>) {
        if self.has_terminator {
            return;
        };
        match stmt {
            Stmt::Expr(expr) => {
                self.compile_expr(expr);
            }
            Stmt::Return(expr) => {
                self.has_terminator = true;
                if let Some(expr) = expr {
                    let val = self.compile_expr(expr);
                    self.builder.ins().return_(&[val]);
                } else {
                    self.builder.ins().return_(&[]);
                }
            }
            Stmt::If { cond, then, else_ } => {
                let cond_block = self.builder.create_block();
                let then_block = self.builder.create_block();
                let else_block = self.builder.create_block();
                let end_block = self.builder.create_block();
                self.builder.ins().jump(cond_block, &[]);
                self.builder.switch_to_block(cond_block);
                self.builder.seal_block(cond_block);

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
                self.variables
                    .declare_value(name, DeclaredVariable::Local(var));
            }
            Stmt::While { cond, body } => {
                let cond_block = self.builder.create_block();
                let body_block = self.builder.create_block();
                let end_block = self.builder.create_block();
                self.builder.ins().jump(cond_block, &[]);
                self.builder.switch_to_block(cond_block);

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
                    self.builder.ins().jump(cond_block, &[]);
                    self.builder.seal_block(cond_block);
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
                match var {
                    DeclaredVariable::Local(var) => self.builder.use_var(*var),
                    DeclaredVariable::Global(data_id, type_) => {
                        let gv = if !self.declared_data_ids.contains_key(data_id) {
                            let new_gv = self
                                .module
                                .declare_data_in_func(*data_id, self.builder.func);
                            self.declared_data_ids.insert(*data_id, new_gv);
                            new_gv
                        } else {
                            *self.declared_data_ids.get(data_id).unwrap()
                        };
                        let ptr_type = self.module.target_config().pointer_type();
                        let addr = self.builder.ins().symbol_value(ptr_type, gv);
                        self.builder
                            .ins()
                            .load(*type_, MemFlagsData::trusted(), addr, 0)
                    }
                }
            }
            // A boolean simply maps to a cranelift 1 or 0 (i8) but is not a number in the code
            Expr::BoolLiteral(val) => self
                .builder
                .ins()
                .iconst(types::I8, if *val { 1 } else { 0 }),
            Expr::Assignment(name, val) => {
                let compiled_val = self.compile_expr(val);
                let var = self.variables.get_value(name).unwrap();
                match var {
                    DeclaredVariable::Local(var) => self.builder.def_var(*var, compiled_val),
                    DeclaredVariable::Global(data_id, _) => {
                        let gv = if !self.declared_data_ids.contains_key(data_id) {
                            let new_gv = self
                                .module
                                .declare_data_in_func(*data_id, self.builder.func);
                            self.declared_data_ids.insert(*data_id, new_gv);
                            new_gv
                        } else {
                            *self.declared_data_ids.get(data_id).unwrap()
                        };

                        let ptr_type = self.module.target_config().pointer_type();
                        let addr = self.builder.ins().symbol_value(ptr_type, gv);
                        self.builder
                            .ins()
                            .store(MemFlagsData::trusted(), compiled_val, addr, 0);
                    }
                }
                compiled_val
            }
        }
    }
}
