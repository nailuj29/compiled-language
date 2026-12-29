use cranelift::codegen::{
    ir::{self, AbiParam, Signature, types},
    isa::CallConv,
};
use parser::{
    ast::{self, Expr, ExprKind},
    spans::{Span, Spanned},
};

use crate::{
    CompileError, HIRLowerer,
    passes::hir::{
        bif::BIFS,
        types::{
            AssignLhs, BinOp, CompKind, FuncSig, HirBlock, HirExpr,
            HirExprKind::{self, BIFCall},
            Type, UnOp,
        },
    },
};

impl HIRLowerer {
    /// Lowers a single AST Expr into an HirExpr.
    pub(super) fn lower_expr(&mut self, expr: Expr) -> Result<HirExpr, CompileError> {
        let (kind, type_) = match expr.node {
            ExprKind::Name(name) => match self.find_name(&name) {
                Some(AssignLhs::Local(lid)) => {
                    (HirExprKind::Local(lid), self.locals[lid.0].type_.clone())
                }
                Some(AssignLhs::Global(gid)) => {
                    (HirExprKind::Global(gid), self.global_types[gid.0].clone())
                }
                None => {
                    return Err(CompileError {
                        location: expr.span,
                        message: "Cannot find variable".to_string(),
                    });
                }
            },
            ExprKind::IntLiteral(int) => (HirExprKind::IntLiteral(int), Type::Int),
            ExprKind::BoolLiteral(boolean) => (HirExprKind::BoolLiteral(boolean), Type::Bool),
            ExprKind::FloatLiteral(float) => (HirExprKind::FloatLiteral(float), Type::Float),
            ExprKind::StringLiteral(string) => {
                (HirExprKind::StringLiteral(string.to_string()), Type::String)
            }
            ExprKind::UnOp(op, rhs) => self.lower_unop(expr.span, op, rhs)?,
            ExprKind::BinOp(lhs, op, rhs) => self.lower_binop(expr.span, lhs, op, rhs)?,
            ExprKind::Call(callee, args) => self.lower_call(*callee, args)?,
        };

        Ok(HirExpr { type_, kind })
    }

    fn lower_call(
        &mut self,
        callee: Expr,
        args: Vec<Expr>,
    ) -> Result<(HirExprKind, Type), CompileError> {
        let mut lowered_args = vec![];
        let mut arg_types = vec![];
        for arg in args.clone().into_iter() {
            let lowered_arg = self.lower_expr(arg)?;
            lowered_args.push(lowered_arg.clone());
            arg_types.push(lowered_arg.type_);
        }
        let expected_sig = FuncSig {
            param_types: arg_types,
            return_type: None,
        };
        let (sig, func_id) = if let ExprKind::Name(name) = callee.node {
            if let Some(func_list) = self.functions.get(&name) {
                if let Some(best) = func_list
                    .iter()
                    .max_by_key(|func| func.0.param_similarity(expected_sig.clone()))
                {
                    if best.0.param_similarity(expected_sig.clone()) == 0 {
                        return Err(CompileError {
                            location: callee.span,
                            message: "No function with a signature matching these arguments found"
                                .to_string(),
                        });
                    }
                    best
                } else {
                    return Err(CompileError {
                        location: callee.span,
                        message: "Undefined function".to_string(),
                    });
                }
            } else {
                let bif_descs = match BIFS.get(&name) {
                    Some(descs) => descs,
                    None => {
                        return Err(CompileError {
                            location: callee.span,
                            message: "Undefined function".to_string(),
                        });
                    }
                };
                let best_desc = bif_descs
                    .iter()
                    .max_by_key(|func| func.sig.param_similarity(expected_sig.clone()))
                    .unwrap();
                {
                    if best_desc.sig.param_similarity(expected_sig.clone()) == 0 {
                        return Err(CompileError {
                            location: callee.span,
                            message: "No function with a signature matching these arguments found"
                                .to_string(),
                        });
                    }
                    let mut lowered_args = vec![];
                    let mut sig = Signature::new(CallConv::SystemV); // Only System-V for now. Maybe build signature in cranelift end?

                    if let Some(ret_type) = best_desc.sig.return_type.clone() {
                        let cl_type: Option<ir::Type> = ret_type.into();
                        sig.returns.push(AbiParam::new(cl_type.unwrap()));
                    }

                    for (arg, type_) in args.into_iter().zip(best_desc.sig.param_types.clone()) {
                        let mut lowered_arg = self.lower_expr(arg)?;
                        if lowered_arg.type_ != type_ {
                            lowered_arg = self.make_cast(type_.clone(), lowered_arg);
                        }
                        lowered_args.push(lowered_arg);
                        let cl_type: Option<ir::Type> = type_.into();
                        sig.params.push(AbiParam::new(cl_type.unwrap()));
                    }

                    return Ok((
                        BIFCall(best_desc.link_name.clone(), sig, lowered_args),
                        best_desc.sig.return_type.clone().unwrap_or(Type::Void),
                    ));
                }
            }
        } else {
            unimplemented!("Functions can only be referred to by name for now");
        };
        let lowered_args = lowered_args
            .into_iter()
            .zip(sig.param_types.clone())
            .map(|(arg, ty)| {
                if arg.type_ == ty {
                    arg
                } else {
                    self.make_cast(Type::Float, arg)
                }
            })
            .collect();
        Ok((
            HirExprKind::Call(*func_id, lowered_args),
            sig.return_type.clone().unwrap_or(Type::Void),
        ))
    }

    fn lower_unop(
        &mut self,
        span: Span,
        op: Spanned<ast::UnOp>,
        rhs: Box<Expr>,
    ) -> Result<(HirExprKind, Type), CompileError> {
        let rhs = self.lower_expr(*rhs.clone())?;
        Ok(match op.node {
            ast::UnOp::Negate => {
                if !(rhs.type_ == Type::Int || rhs.type_ == Type::Float) {
                    return Err(CompileError {
                        location: span,
                        message: "Unary negation can only be applied to numbers".to_string(),
                    });
                }
                (
                    HirExprKind::Unary(
                        if rhs.type_ == Type::Int {
                            UnOp::IntNegate
                        } else {
                            UnOp::FloatNegate
                        },
                        Box::new(rhs.clone()),
                    ),
                    rhs.type_,
                )
            }
            ast::UnOp::Not => {
                if rhs.type_ != Type::Bool {
                    return Err(CompileError {
                        location: span,
                        message: "Boolean negation can only be applied to booleans".to_string(),
                    });
                }
                (
                    HirExprKind::Unary(UnOp::BoolNot, Box::new(rhs.clone())),
                    rhs.type_,
                )
            }
        })
    }

    pub(super) fn lower_binop(
        &mut self,
        span: Span,
        lhs: Box<Expr>,
        op: Spanned<ast::BinOp>,
        rhs: Box<Expr>,
    ) -> Result<(HirExprKind, Type), CompileError> {
        let mut lhs = self.lower_expr(*lhs)?;
        let mut rhs = self.lower_expr(*rhs)?;
        if lhs.type_ != rhs.type_ {
            (lhs, rhs) = self.cast_bin(lhs, rhs, span)?;
        }
        let op = match op.node {
            ast::BinOp::Add => {
                if lhs.type_ == Type::String {
                    let mut sig = Signature::new(CallConv::SystemV); // Only System-V for now. Maybe build signature in cranelift end?
                    sig.params.push(AbiParam::new(types::I64));
                    sig.params.push(AbiParam::new(types::I64));
                    sig.returns.push(AbiParam::new(types::I64));
                    return Ok((
                        HirExprKind::BIFCall(
                            "$$3bif12stringConcat2sss".to_string(),
                            sig,
                            vec![lhs, rhs],
                        ),
                        Type::String,
                    ));
                } else if lhs.type_ == Type::Int {
                    BinOp::IntAdd
                } else if lhs.type_ == Type::Float {
                    BinOp::FloatAdd
                } else {
                    return Err(CompileError {
                        location: op.span,
                        message: "Addition only works on numbers and strings".to_string(),
                    });
                }
            }
            ast::BinOp::Sub => {
                if lhs.type_ == Type::Int {
                    BinOp::IntSub
                } else if lhs.type_ == Type::Float {
                    BinOp::FloatSub
                } else {
                    return Err(CompileError {
                        location: op.span,
                        message: "Subtraction only works on numbers".to_string(),
                    });
                }
            }
            ast::BinOp::Mul => {
                if lhs.type_ == Type::Int {
                    BinOp::IntMul
                } else if lhs.type_ == Type::Float {
                    BinOp::FloatMul
                } else {
                    return Err(CompileError {
                        location: op.span,
                        message: "Multiplication only works on numbers".to_string(),
                    });
                }
            }
            ast::BinOp::Div => {
                if lhs.type_ == Type::Int {
                    BinOp::IntSDiv
                } else if lhs.type_ == Type::Float {
                    BinOp::FloatDiv
                } else {
                    return Err(CompileError {
                        location: op.span,
                        message: "Division only works on numbers".to_string(),
                    });
                }
            }
            ast::BinOp::Mod => {
                if lhs.type_ == Type::Int {
                    BinOp::IntMod
                } else {
                    return Err(CompileError {
                        location: op.span,
                        message: "Modulo only works on integers".to_string(),
                    });
                }
            }
            ast::BinOp::Eq => {
                if lhs.type_ == Type::String {
                    let mut sig = Signature::new(CallConv::SystemV); // Only System-V for now. Maybe build signature in cranelift end?
                    sig.params.push(AbiParam::new(types::I64));
                    sig.params.push(AbiParam::new(types::I64));
                    sig.returns.push(AbiParam::new(types::I8));
                    return Ok((
                        HirExprKind::BIFCall(
                            "$$3bif8stringEq2ssb".to_string(),
                            sig,
                            vec![lhs, rhs],
                        ),
                        Type::Bool,
                    ));
                }
                (if lhs.type_ == Type::Float {
                    BinOp::FloatCompare
                } else if lhs.type_ == Type::Void {
                    return Err(CompileError {
                        location: op.span,
                        message: "Invalid types for equality".to_string(),
                    });
                } else {
                    BinOp::IntCompare
                })(CompKind::Eq)
            }
            ast::BinOp::Ne => {
                if lhs.type_ == Type::String {
                    let mut sig = Signature::new(CallConv::SystemV); // Only System-V for now. Maybe build signature in cranelift end?
                    sig.params.push(AbiParam::new(types::I64));
                    sig.params.push(AbiParam::new(types::I64));
                    sig.returns.push(AbiParam::new(types::I8));
                    let eq = HirExpr {
                        type_: Type::Bool,
                        kind: HirExprKind::BIFCall(
                            "$$3bif8stringEq2ssb".to_string(),
                            sig,
                            vec![lhs, rhs],
                        ),
                    };
                    return Ok((HirExprKind::Unary(UnOp::BoolNot, Box::new(eq)), Type::Bool));
                }
                (if lhs.type_ == Type::Float {
                    BinOp::FloatCompare
                } else if lhs.type_ == Type::Void {
                    return Err(CompileError {
                        location: op.span,
                        message: "Invalid types for equality".to_string(),
                    });
                } else {
                    BinOp::IntCompare
                })(CompKind::Ne)
            }
            ast::BinOp::Le => (if lhs.type_ == Type::Int {
                BinOp::IntCompare
            } else if lhs.type_ == Type::Float {
                BinOp::FloatCompare
            } else {
                return Err(CompileError {
                    location: op.span,
                    message: "Comparisons only work on numbers".to_string(),
                });
            })(CompKind::Le),
            ast::BinOp::Lt => (if lhs.type_ == Type::Int {
                BinOp::IntCompare
            } else if lhs.type_ == Type::Float {
                BinOp::FloatCompare
            } else {
                return Err(CompileError {
                    location: op.span,
                    message: "Comparisons only work on numbers".to_string(),
                });
            })(CompKind::Lt),
            ast::BinOp::Ge => (if lhs.type_ == Type::Int {
                BinOp::IntCompare
            } else if lhs.type_ == Type::Float {
                BinOp::FloatCompare
            } else {
                return Err(CompileError {
                    location: op.span,
                    message: "Comparisons only work on numbers".to_string(),
                });
            })(CompKind::Ge),
            ast::BinOp::Gt => (if lhs.type_ == Type::Int {
                BinOp::IntCompare
            } else if lhs.type_ == Type::Float {
                BinOp::FloatCompare
            } else {
                return Err(CompileError {
                    location: op.span,
                    message: "Comparisons only work on numbers".to_string(),
                });
            })(CompKind::Gt),
            ast::BinOp::And => {
                if lhs.type_ != Type::Bool {
                    return Err(CompileError {
                        location: span,
                        message: "Boolean AND cannot be applied to these types".to_string(),
                    });
                }
                return Ok((
                    HirExprKind::If {
                        cond: Box::new(lhs),
                        then: HirBlock {
                            stmts: vec![],
                            tail: Some(Box::new(rhs)),
                        },
                        else_: HirBlock {
                            stmts: vec![],
                            tail: Some(Box::new(HirExpr {
                                type_: Type::Bool,
                                kind: HirExprKind::BoolLiteral(false),
                            })),
                        },
                    },
                    Type::Bool,
                ));
            }
            ast::BinOp::Or => {
                if lhs.type_ != Type::Bool {
                    return Err(CompileError {
                        location: span,
                        message: "Boolean OR cannot be applied to these types".to_string(),
                    });
                }
                return Ok((
                    HirExprKind::If {
                        cond: Box::new(lhs),
                        then: HirBlock {
                            stmts: vec![],
                            tail: Some(Box::new(HirExpr {
                                type_: Type::Bool,
                                kind: HirExprKind::BoolLiteral(true),
                            })),
                        },
                        else_: HirBlock {
                            stmts: vec![],
                            tail: Some(Box::new(rhs)),
                        },
                    },
                    Type::Bool,
                ));
            }
        };
        let type_ = match op {
            BinOp::IntCompare(_) | BinOp::FloatCompare(_) => Type::Bool,
            _ => rhs.type_.clone(),
        };
        Ok((HirExprKind::Binary(op, Box::new(lhs), Box::new(rhs)), type_))
    }

    fn make_cast(&self, into: Type, expr: HirExpr) -> HirExpr {
        HirExpr {
            type_: into.clone(),
            kind: HirExprKind::Cast {
                into,
                expr: Box::new(expr),
            },
        }
    }

    fn cast_bin(
        &self,
        lhs: HirExpr,
        rhs: HirExpr,
        loc: Span,
    ) -> Result<(HirExpr, HirExpr), CompileError> {
        if !(lhs.type_ == Type::Int || lhs.type_ == Type::Float)
            || !(rhs.type_ == Type::Int || rhs.type_ == Type::Float)
        {
            return Err(CompileError {
                location: loc,
                message: "Cannot cast non-numeric operands".to_string(),
            });
        }

        if lhs.type_ == Type::Int {
            let new_lhs = self.make_cast(Type::Float, lhs);

            Ok((new_lhs, rhs))
        } else {
            let new_rhs = self.make_cast(Type::Float, rhs);

            Ok((lhs, new_rhs))
        }
    }
}
