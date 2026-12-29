use std::collections::HashMap;

use cranelift::{
    codegen::ir::{
        self, Block, BlockArg, GlobalValue, InstBuilder, MemFlagsData, Value,
        condcodes::{FloatCC, IntCC},
        types,
    },
    frontend::{FunctionBuilder, Variable},
    object::ObjectModule,
};
use cranelift_module::{DataDescription, DataId, Linkage, Module};

use crate::passes::{
    cranelift::declarations::DeclaredFunc,
    hir::types::{AssignLhs, BinOp, CompKind, HirExpr, HirExprKind, HirStmt, UnOp},
};

/// A utility struct to compile a single function, temporarily taking ownership of the Compiler's fields
pub struct FunctionTranslator<'a> {
    pub builder: FunctionBuilder<'a>,
    pub module: &'a mut ObjectModule,
    pub globals: &'a mut Vec<DataId>,
    pub variables: &'a mut Vec<Variable>,
    pub functions: &'a Vec<DeclaredFunc>,
    has_terminator: bool,
    declared_data_ids: HashMap<DataId, GlobalValue>,
    loops: Vec<(Block, Block)>,
}

impl<'a> FunctionTranslator<'a> {
    /// Creates a new FunctionTranslator
    pub fn new(
        builder: FunctionBuilder<'a>,
        module: &'a mut ObjectModule,
        variables: &'a mut Vec<Variable>,
        globals: &'a mut Vec<DataId>,
        functions: &'a Vec<DeclaredFunc>,
    ) -> Self {
        Self {
            builder,
            module,
            globals: globals,
            variables: variables,
            functions,
            has_terminator: false,
            declared_data_ids: HashMap::new(),
            loops: vec![],
        }
    }

    /// Compiles a single statement
    pub fn compile_stmt(&mut self, stmt: HirStmt) {
        if self.has_terminator {
            return;
        };
        match stmt {
            HirStmt::Expr(expr) => {
                self.compile_expr(expr);
            }
            HirStmt::Return(expr) => {
                if let Some(expr) = expr {
                    let val = self.compile_expr(expr).unwrap();
                    self.builder.ins().return_(&[val]);
                } else {
                    self.builder.ins().return_(&[]);
                }
                self.has_terminator = true;
            }
            HirStmt::Loop(body) => {
                let body_block = self.builder.create_block();
                let end_block = self.builder.create_block();

                self.builder.ins().jump(body_block, &[]);
                self.loops.push((body_block, end_block));

                self.builder.switch_to_block(body_block);
                for stmt in body.stmts {
                    self.compile_stmt(stmt);
                }

                if !self.has_terminator {
                    self.builder.ins().jump(body_block, &[]);
                } else {
                    self.has_terminator = false;
                }

                self.builder.switch_to_block(end_block);
                self.builder.seal_block(body_block);
                self.builder.seal_block(end_block);
                self.loops.pop();
            }
            HirStmt::Break => {
                self.has_terminator = true;
                let end_block = self.loops.last().unwrap().1;
                self.builder.ins().jump(end_block, &[]);
            }
            HirStmt::Continue => {
                self.has_terminator = true;
                let body_block = self.loops.last().unwrap().0;
                self.builder.ins().jump(body_block, &[]);
            }
            HirStmt::Assign(lhs, val) => {
                let compiled_val = self.compile_expr(val).unwrap();
                match lhs {
                    AssignLhs::Local(lid) => {
                        self.builder.def_var(self.variables[lid.0], compiled_val)
                    }
                    AssignLhs::Global(gid) => {
                        let data_id = self.globals[gid.0];
                        let gv = if !self.declared_data_ids.contains_key(&data_id) {
                            let new_gv =
                                self.module.declare_data_in_func(data_id, self.builder.func);
                            self.declared_data_ids.insert(data_id, new_gv);
                            new_gv
                        } else {
                            *self.declared_data_ids.get(&data_id).unwrap()
                        };

                        let ptr_type = self.module.target_config().pointer_type();
                        let addr = self.builder.ins().symbol_value(ptr_type, gv);
                        self.builder
                            .ins()
                            .store(MemFlagsData::trusted(), compiled_val, addr, 0);
                    }
                }
            }
        }
    }

    /// Compiles a single expression
    fn compile_expr(&mut self, expr: HirExpr) -> Option<Value> {
        Some(match expr.kind {
            HirExprKind::IntLiteral(lit) => self.builder.ins().iconst(types::I64, lit),
            HirExprKind::FloatLiteral(lit) => self.builder.ins().f64const(lit),
            HirExprKind::StringLiteral(str) => {
                let data = self.generate_string_data(str);
                let ptr_type = self.module.target_config().pointer_type();

                let gv = self.module.declare_data_in_func(data, self.builder.func);

                self.builder.ins().symbol_value(ptr_type, gv)
            }
            HirExprKind::Binary(op, lhs, rhs) => {
                let lhs_value = self.compile_expr(*lhs)?;
                let rhs_value = self.compile_expr(*rhs)?;

                match op {
                    BinOp::IntAdd => self.builder.ins().iadd(lhs_value, rhs_value),
                    BinOp::IntSub => self.builder.ins().isub(lhs_value, rhs_value),
                    BinOp::IntMul => self.builder.ins().imul(lhs_value, rhs_value),
                    BinOp::IntSDiv => self.builder.ins().sdiv(lhs_value, rhs_value),
                    BinOp::IntMod => self.builder.ins().srem(lhs_value, rhs_value),
                    BinOp::FloatAdd => self.builder.ins().fadd(lhs_value, rhs_value),
                    BinOp::FloatSub => self.builder.ins().fsub(lhs_value, rhs_value),
                    BinOp::FloatMul => self.builder.ins().fmul(lhs_value, rhs_value),
                    BinOp::FloatDiv => self.builder.ins().fdiv(lhs_value, rhs_value),
                    BinOp::IntCompare(kind) => match kind {
                        CompKind::Eq => self.builder.ins().icmp(IntCC::Equal, lhs_value, rhs_value),
                        CompKind::Ne => {
                            self.builder
                                .ins()
                                .icmp(IntCC::NotEqual, lhs_value, rhs_value)
                        }
                        CompKind::Lt => {
                            self.builder
                                .ins()
                                .icmp(IntCC::SignedLessThan, lhs_value, rhs_value)
                        }
                        CompKind::Le => self.builder.ins().icmp(
                            IntCC::SignedLessThanOrEqual,
                            lhs_value,
                            rhs_value,
                        ),
                        CompKind::Gt => {
                            self.builder
                                .ins()
                                .icmp(IntCC::SignedGreaterThan, lhs_value, rhs_value)
                        }
                        CompKind::Ge => self.builder.ins().icmp(
                            IntCC::SignedGreaterThanOrEqual,
                            lhs_value,
                            rhs_value,
                        ),
                    },
                    BinOp::FloatCompare(kind) => match kind {
                        CompKind::Eq => {
                            self.builder
                                .ins()
                                .fcmp(FloatCC::Equal, lhs_value, rhs_value)
                        }
                        CompKind::Ne => {
                            self.builder
                                .ins()
                                .fcmp(FloatCC::NotEqual, lhs_value, rhs_value)
                        }
                        CompKind::Lt => {
                            self.builder
                                .ins()
                                .fcmp(FloatCC::LessThan, lhs_value, rhs_value)
                        }
                        CompKind::Le => {
                            self.builder
                                .ins()
                                .fcmp(FloatCC::LessThanOrEqual, lhs_value, rhs_value)
                        }
                        CompKind::Gt => {
                            self.builder
                                .ins()
                                .fcmp(FloatCC::GreaterThan, lhs_value, rhs_value)
                        }
                        CompKind::Ge => self.builder.ins().fcmp(
                            FloatCC::GreaterThanOrEqual,
                            lhs_value,
                            rhs_value,
                        ),
                    },
                }
            }
            HirExprKind::Unary(op, rhs) => {
                let rhs_value = self.compile_expr(*rhs)?;
                match op {
                    UnOp::IntNegate => self.builder.ins().ineg(rhs_value),
                    UnOp::FloatNegate => self.builder.ins().fneg(rhs_value),
                    UnOp::BoolNot => self.builder.ins().bxor_imm_u(rhs_value, 1), // Flip the last bit
                }
            }
            HirExprKind::Local(lid) => {
                let var = self.variables[lid.0];
                self.builder.use_var(var)
            }
            HirExprKind::Global(gid) => {
                let data_id = self.globals[gid.0];
                let gv = if !self.declared_data_ids.contains_key(&data_id) {
                    let new_gv = self.module.declare_data_in_func(data_id, self.builder.func);
                    self.declared_data_ids.insert(data_id, new_gv);
                    new_gv
                } else {
                    *self.declared_data_ids.get(&data_id).unwrap()
                };
                let ptr_type = self.module.target_config().pointer_type();
                let addr = self.builder.ins().symbol_value(ptr_type, gv);
                let type_: Option<ir::Type> = expr.type_.into();
                self.builder
                    .ins()
                    .load(type_.unwrap(), MemFlagsData::trusted(), addr, 0)
            }

            HirExprKind::If { cond, then, else_ } => {
                let cond_value = self.compile_expr(*cond)?;
                let then_block = self.builder.create_block();
                let else_block = self.builder.create_block();
                let end_block = self.builder.create_block();

                self.builder
                    .ins()
                    .brif(cond_value, then_block, &[], else_block, &[]);

                self.builder.switch_to_block(then_block);
                self.builder.seal_block(then_block);
                for stmt in then.stmts {
                    self.compile_stmt(stmt);
                }

                let then_tail = then.tail.map(|tail| self.compile_expr(*tail).unwrap());

                if !self.has_terminator {
                    if let Some(expr) = then_tail {
                        self.builder.ins().jump(end_block, &[BlockArg::Value(expr)]);
                    } else {
                        self.builder.ins().jump(end_block, &[]);
                    }
                } else {
                    self.has_terminator = false;
                }

                self.builder.switch_to_block(else_block);
                self.builder.seal_block(else_block);
                for stmt in else_.stmts {
                    self.compile_stmt(stmt);
                }

                let else_tail = else_.tail.map(|tail| self.compile_expr(*tail).unwrap());

                if !self.has_terminator {
                    if let Some(expr) = else_tail {
                        self.builder.ins().jump(end_block, &[BlockArg::Value(expr)]);
                    } else {
                        self.builder.ins().jump(end_block, &[]);
                    }
                } else {
                    self.has_terminator = false;
                }

                self.builder.switch_to_block(end_block);
                let type_: Option<ir::Type> = expr.type_.into();
                if let Some(type_) = type_ {
                    self.builder.append_block_param(end_block, type_.into());
                }
                self.builder.seal_block(end_block);

                return if let Some(_) = then_tail {
                    Some(self.builder.block_params(end_block)[0])
                } else {
                    None
                };
            }

            HirExprKind::Call(func, args) => {
                let func = self.functions[func.0].clone();
                let arg_values = args
                    .into_iter()
                    .map(|arg| self.compile_expr(arg).unwrap())
                    .collect::<Vec<Value>>()
                    .into_boxed_slice();
                let func_ref = self.module.declare_func_in_func(func.id, self.builder.func);
                let inst = self.builder.ins().call(func_ref, &arg_values);
                let results = self.builder.inst_results(inst);
                if results.len() == 0 {
                    return None;
                } else {
                    results[0]
                }
            }

            HirExprKind::Cast { expr, .. } => {
                let expr_value = self.compile_expr(*expr).unwrap();
                self.builder.ins().fcvt_from_sint(types::F64, expr_value)
            }

            HirExprKind::BIFCall(name, sig, args) => {
                let func_id = self
                    .module
                    .declare_function(name.as_str(), Linkage::Import, &sig)
                    .unwrap();
                let arg_values = args
                    .into_iter()
                    .map(|arg| self.compile_expr(arg).unwrap())
                    .collect::<Vec<Value>>()
                    .into_boxed_slice();
                let func_ref = self.module.declare_func_in_func(func_id, self.builder.func);
                let inst = self.builder.ins().call(func_ref, &arg_values);
                let results = self.builder.inst_results(inst);
                if results.len() == 0 {
                    return None;
                } else {
                    results[0]
                }
            }

            // A boolean simply maps to a cranelift 1 or 0 (i8) but is not a number in the code
            HirExprKind::BoolLiteral(val) => self
                .builder
                .ins()
                .iconst(types::I8, if val { 1 } else { 0 }),
        })
    }

    fn generate_string_data(&mut self, data: String) -> DataId {
        let data_id_str = self.module.declare_anonymous_data(false, false).unwrap();
        let mut data_desc_str = DataDescription::new();
        data_desc_str.define(data.clone().into_bytes().into_boxed_slice());
        self.module
            .define_data(data_id_str, &data_desc_str)
            .unwrap();

        let mut header = vec![0u8; 16]; // { 0..7: size, 8..15: ptr }
        header[0..8].copy_from_slice(&data.len().to_ne_bytes());

        let data_id_object = self.module.declare_anonymous_data(false, false).unwrap();
        let mut data_desc_object = DataDescription::new();
        data_desc_object.set_align(8);
        let str_gv = self
            .module
            .declare_data_in_data(data_id_str, &mut data_desc_object);
        data_desc_object.write_data_addr(8, str_gv, 0);
        data_desc_object.define(header.into_boxed_slice());

        self.module
            .define_data(data_id_object, &data_desc_object)
            .unwrap();

        data_id_object
    }
}
