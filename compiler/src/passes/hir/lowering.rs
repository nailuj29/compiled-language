use std::collections::HashMap;

use cranelift::codegen::{
    ir::{self, AbiParam, Signature, types},
    isa::CallConv,
};
use parser::{
    ast::{self, Expr, ExprKind, Stmt, StmtKind},
    spans::Span,
};

use crate::{
    CompileError,
    passes::hir::{
        bif::BIFS,
        types::{HirExprKind::BIFCall, *},
    },
    scoping::ScopedMap,
};

/// A struct of the required data to lower a program from an AST to HIR.
pub struct HIRLowerer {
    scopes: ScopedMap<String, LocalId>,
    locals: Vec<Local>,

    globals: HashMap<String, GlobalId>,
    pub global_types: Vec<Type>,

    functions: HashMap<String, Vec<(FuncSig, FuncId)>>,
    pub function_sigs: Vec<FuncSig>,
}

impl HIRLowerer {
    /// Creates a new HIR Lowerer
    pub fn new() -> Self {
        Self {
            scopes: ScopedMap::new(),
            locals: vec![],
            globals: HashMap::new(),
            global_types: vec![],
            functions: HashMap::new(),
            function_sigs: vec![],
        }
    }

    fn mangle(&self, mod_name: &str, name: &str, sig: FuncSig) -> String {
        return format!(
            "$${}{mod_name}{}{name}{}",
            mod_name.len(),
            name.len(),
            sig.mangled(),
        );
    }

    /// Gets the next global ID and declares it in the globals map.
    fn next_global_id(&mut self, name: &str) -> GlobalId {
        let id = GlobalId(self.global_types.len());

        self.globals.insert(name.to_string(), id);

        id
    }

    /// Gets the next global ID and declares it in the functions map.
    fn next_func_id(&mut self, name: &str, sig: FuncSig) -> FuncId {
        let id = FuncId(self.function_sigs.len());

        if self.functions.contains_key(name) {
            let id_vec = self.functions.get_mut(name).unwrap();
            id_vec.push((sig.clone(), id));
        } else {
            self.functions
                .insert(name.to_string(), vec![(sig.clone(), id)]);
        }

        self.function_sigs.push(sig);

        id
    }

    /// Gets the next local ID and declares it in the locals vector and the scoped map.
    fn next_local_id(&mut self, name: &str, type_: Type) -> LocalId {
        let id = LocalId(self.locals.len());

        self.scopes.declare_value(name.to_string(), id);
        self.locals.push(Local { type_ });

        id
    }

    fn declare_all(&mut self, program: Vec<Stmt>) -> Result<(), CompileError> {
        for decl in program {
            match decl.node {
                StmtKind::FunctionDecl {
                    name,
                    return_type,
                    arg_types,
                    ..
                } => {
                    let param_types = arg_types.iter().map(|&ty| ty.into()).collect();
                    let return_type = return_type.map(|ty| ty.into());
                    let sig = FuncSig {
                        param_types,
                        return_type,
                    };
                    self.next_func_id(name, sig);
                }
                StmtKind::VarDecl { name, type_, .. } => {
                    self.next_global_id(name);
                    self.global_types.push(type_.map(|ty| ty.into()).unwrap());
                }
                _ => unreachable!("Parser won't emit these at the top level"),
            }
        }

        Ok(())
    }

    /// Lowers a progam into HIR
    pub fn lower_program(
        &mut self,
        mod_name: &str,
        program: Vec<Stmt>,
    ) -> Result<Program, CompileError> {
        let mut globals = vec![];
        let mut functions = vec![];
        self.declare_all(program.clone())?;

        for decl in program {
            self.scopes = ScopedMap::new();
            self.locals = vec![];

            match decl.node {
                StmtKind::FunctionDecl {
                    name,
                    return_type,
                    args,
                    arg_types,
                    body,
                } => {
                    for (arg, type_) in args.iter().zip(arg_types.clone()) {
                        self.next_local_id(arg, type_.into());
                    }
                    let body = self.lower_block(body)?;
                    let sig = FuncSig {
                        param_types: arg_types.iter().map(|&ty| ty.into()).collect(),
                        return_type: return_type.map(|ty| ty.into()),
                    };
                    functions.push(Function {
                        id: self
                            .functions
                            .get(name)
                            .unwrap()
                            .iter()
                            .filter(|(s, _)| *s == sig)
                            .next()
                            .unwrap()
                            .1,
                        name: if name == "main" {
                            "__entry".to_string()
                        } else {
                            self.mangle(mod_name, name, sig)
                        },
                        params: args.iter().enumerate().map(|(i, _)| LocalId(i)).collect(),
                        return_type: return_type.map_or(Type::Void, |ty| ty.into()),
                        locals: std::mem::take(&mut self.locals),
                        body,
                    });
                }
                StmtKind::VarDecl {
                    name, initializer, ..
                } => {
                    let initializer = self.lower_expr(initializer)?;
                    let global = Global {
                        sym_name: name.to_string(),
                        id: self.globals.get(name).copied().unwrap(),
                        type_: initializer.clone().type_,
                        initializer,
                    };
                    globals.push(global);
                }
                _ => unreachable!("Parser won't emit these at the top level"),
            }
        }

        Ok(Program { globals, functions })
    }

    /// Lowers a group of AST statements into an HirBlock
    fn lower_block(&mut self, block: Vec<Stmt>) -> Result<HirBlock, CompileError> {
        self.scopes.push_new_scope();
        let body: Result<Vec<_>, _> = block
            .into_iter()
            .map(|stmt| self.lower_stmt(stmt))
            .collect();
        self.scopes.pop_scope();

        Ok(HirBlock {
            stmts: body?,
            tail: None,
        })
    }

    /// Lowers a single AST Stmt into an HIRStmt
    fn lower_stmt(&mut self, stmt: Stmt) -> Result<HirStmt, CompileError> {
        let res = match stmt.node {
            StmtKind::Assignment(name, rhs) => {
                let expr = self.lower_expr(rhs.clone())?;
                let lhs = self.find_name(name).unwrap();
                match lhs {
                    AssignLhs::Global(GlobalId(gid)) => {
                        let global_type = self.global_types[gid].clone();
                        if global_type != expr.type_ {
                            return Err(CompileError {
                                location: rhs.span,
                                message: "Incorrect type".to_string(),
                            });
                        }
                    }
                    AssignLhs::Local(LocalId(lid)) => {
                        let local_type = self.locals[lid].type_.clone();
                        if local_type != expr.type_ {
                            return Err(CompileError {
                                location: rhs.span,
                                message: "Incorrect type".to_string(),
                            });
                        }
                    }
                }
                HirStmt::Assign(lhs, expr)
            }
            StmtKind::Expr(expr) => {
                let expr = self.lower_expr(expr)?;
                HirStmt::Expr(expr)
            }
            StmtKind::VarDecl {
                name,
                type_,
                initializer,
            } => {
                let init = self.lower_expr(initializer.clone())?;
                if !type_.map_or(true, |ty| init.type_ == ty.into()) {
                    return Err(CompileError {
                        location: initializer.span,
                        message: "Incorrect type for variable initializer".to_string(),
                    });
                }
                let lid = self.next_local_id(name, init.type_.clone());
                HirStmt::Assign(AssignLhs::Local(lid), init)
            }
            StmtKind::If { cond, then, else_ } => {
                let cond_expr = self.lower_expr(cond.clone())?;
                let then = self.lower_block(then)?;
                let else_ = self.lower_block(else_)?;

                if cond_expr.type_ != Type::Bool {
                    return Err(CompileError {
                        location: cond.span,
                        message: "If statement condition must be a boolean".to_string(),
                    });
                }

                HirStmt::Expr(HirExpr {
                    type_: Type::Void,
                    kind: HirExprKind::If {
                        cond: Box::new(cond_expr),
                        then: then,
                        else_: else_,
                    },
                })
            }
            StmtKind::Return(expr) => {
                let lowered_expr = expr.map(|x| self.lower_expr(x)).transpose()?;

                HirStmt::Return(lowered_expr)
            }
            StmtKind::While { cond, body } => {
                let cond_expr = self.lower_expr(cond.clone())?;

                if cond_expr.type_ != Type::Bool {
                    return Err(CompileError {
                        location: cond.span,
                        message: "While loop condition must be a boolean".to_string(),
                    });
                }

                let cond_check = HirStmt::Expr(HirExpr {
                    type_: Type::Void,
                    kind: HirExprKind::If {
                        cond: Box::new(cond_expr),
                        then: HirBlock {
                            stmts: vec![],
                            tail: None,
                        },
                        else_: HirBlock {
                            stmts: vec![HirStmt::Break],
                            tail: None,
                        },
                    },
                });

                let mut body = self.lower_block(body)?;

                body.stmts.insert(0, cond_check);

                HirStmt::Loop(body)
            }
            StmtKind::Break => HirStmt::Break,
            StmtKind::Continue => HirStmt::Continue,
            _ => unreachable!("Parser should not allow this at this scope"),
        };

        Ok(res)
    }

    /// Finds a name that has been used, returning its AssignLhs
    fn find_name(&mut self, name: &str) -> Option<AssignLhs> {
        if let Some(lid) = self.scopes.get_copied(name) {
            Some(AssignLhs::Local(lid))
        } else {
            self.globals.get(name).copied().map(AssignLhs::Global)
        }
    }

    /// Lowers a single AST Expr into an HirExpr.
    fn lower_expr(&mut self, expr: Expr) -> Result<HirExpr, CompileError> {
        let (kind, type_) = match expr.node {
            ExprKind::Name(name) => match self.find_name(name) {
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
            ExprKind::UnOp(op, rhs) => {
                let rhs = self.lower_expr(*rhs.clone())?;
                match op.node {
                    ast::UnOp::Negate => {
                        if !(rhs.type_ == Type::Int || rhs.type_ == Type::Float) {
                            return Err(CompileError {
                                location: expr.span,
                                message: "Unary negation can only be applied to numbers"
                                    .to_string(),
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
                                location: expr.span,
                                message: "Boolean negation can only be applied to booleans"
                                    .to_string(),
                            });
                        }
                        (
                            HirExprKind::Unary(UnOp::BoolNot, Box::new(rhs.clone())),
                            rhs.type_,
                        )
                    }
                }
            }
            ExprKind::BinOp(lhs, op, rhs) => {
                let mut lhs = self.lower_expr(*lhs)?;
                let mut rhs = self.lower_expr(*rhs)?;

                if lhs.type_ != rhs.type_ {
                    (lhs, rhs) = self.cast_bin(lhs, rhs, expr.span)?;
                }
                let op = match op.node {
                    ast::BinOp::Add => {
                        if lhs.type_ == Type::String {
                            let mut sig = Signature::new(CallConv::SystemV); // Only System-V for now. Maybe build signature in cranelift end?
                            sig.params.push(AbiParam::new(types::I64));
                            sig.params.push(AbiParam::new(types::I64));
                            sig.returns.push(AbiParam::new(types::I64));
                            return Ok(HirExpr {
                                type_: Type::String,
                                kind: HirExprKind::BIFCall(
                                    "$$3bif12stringConcat2sss".to_string(),
                                    sig,
                                    vec![lhs, rhs],
                                ),
                            });
                        } else if lhs.type_ == Type::Int {
                            BinOp::IntAdd
                        } else {
                            BinOp::FloatAdd
                        }
                    }
                    ast::BinOp::Sub => {
                        if lhs.type_ == Type::Int {
                            BinOp::IntSub
                        } else {
                            BinOp::FloatSub
                        }
                    }
                    ast::BinOp::Mul => {
                        if lhs.type_ == Type::Int {
                            BinOp::IntMul
                        } else {
                            BinOp::FloatMul
                        }
                    }
                    ast::BinOp::Div => {
                        if lhs.type_ == Type::Int {
                            BinOp::IntSDiv
                        } else {
                            BinOp::FloatDiv
                        }
                    }
                    ast::BinOp::Eq => {
                        if lhs.type_ == Type::String {
                            let mut sig = Signature::new(CallConv::SystemV); // Only System-V for now. Maybe build signature in cranelift end?
                            sig.params.push(AbiParam::new(types::I64));
                            sig.params.push(AbiParam::new(types::I64));
                            sig.returns.push(AbiParam::new(types::I8));
                            return Ok(HirExpr {
                                type_: Type::Bool,
                                kind: HirExprKind::BIFCall(
                                    "$$3bif8stringEq2ssb".to_string(),
                                    sig,
                                    vec![lhs, rhs],
                                ),
                            });
                        }
                        (if lhs.type_ == Type::Int {
                            BinOp::IntCompare
                        } else {
                            BinOp::FloatCompare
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
                            return Ok(HirExpr {
                                type_: Type::Bool,
                                kind: HirExprKind::Unary(UnOp::BoolNot, Box::new(eq)),
                            });
                        }
                        (if lhs.type_ == Type::Int {
                            BinOp::IntCompare
                        } else {
                            BinOp::FloatCompare
                        })(CompKind::Ne)
                    }
                    ast::BinOp::Le => (if lhs.type_ == Type::Int {
                        BinOp::IntCompare
                    } else {
                        BinOp::FloatCompare
                    })(CompKind::Le),
                    ast::BinOp::Lt => (if lhs.type_ == Type::Int {
                        BinOp::IntCompare
                    } else {
                        BinOp::FloatCompare
                    })(CompKind::Lt),
                    ast::BinOp::Ge => (if lhs.type_ == Type::Int {
                        BinOp::IntCompare
                    } else {
                        BinOp::FloatCompare
                    })(CompKind::Ge),
                    ast::BinOp::Gt => (if lhs.type_ == Type::Int {
                        BinOp::IntCompare
                    } else {
                        BinOp::FloatCompare
                    })(CompKind::Gt),
                    ast::BinOp::And => {
                        if lhs.type_ != Type::Bool {
                            return Err(CompileError {
                                location: expr.span,
                                message: "Boolean AND cannot be applied to these types".to_string(),
                            });
                        }
                        return Ok(HirExpr {
                            type_: Type::Bool,
                            kind: HirExprKind::If {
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
                        });
                    }
                    ast::BinOp::Or => {
                        if lhs.type_ != Type::Bool {
                            return Err(CompileError {
                                location: expr.span,
                                message: "Boolean OR cannot be applied to these types".to_string(),
                            });
                        }
                        return Ok(HirExpr {
                            type_: Type::Bool,
                            kind: HirExprKind::If {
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
                        });
                    }
                };

                let type_ = match op {
                    BinOp::IntCompare(_) | BinOp::FloatCompare(_) => Type::Bool,
                    _ => rhs.type_.clone(),
                };

                (HirExprKind::Binary(op, Box::new(lhs), Box::new(rhs)), type_)
            }
            ExprKind::Call(callee, args) => {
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
                    if let Some(func_list) = self.functions.get(name) {
                        if let Some(best) = func_list
                            .iter()
                            .max_by_key(|func| func.0.param_similarity(expected_sig.clone()))
                        {
                            if best.0.param_similarity(expected_sig.clone()) == 0 {
                                return Err(CompileError {
                                    location: callee.span,
                                    message: "No function with a signature matching these arguments found".to_string(),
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
                        let bif_descs = match BIFS.get(name) {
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
                                    message: "No function with a signature matching these arguments found".to_string(),
                                });
                            }
                            let mut lowered_args = vec![];
                            let mut sig = Signature::new(CallConv::SystemV); // Only System-V for now. Maybe build signature in cranelift end?

                            if let Some(ret_type) = best_desc.sig.return_type.clone() {
                                let cl_type: Option<ir::Type> = ret_type.into();
                                sig.returns.push(AbiParam::new(cl_type.unwrap()));
                            }

                            for (arg, type_) in
                                args.into_iter().zip(best_desc.sig.param_types.clone())
                            {
                                let mut lowered_arg = self.lower_expr(arg)?;
                                if lowered_arg.type_ != type_ {
                                    lowered_arg = self.make_cast(type_.clone(), lowered_arg);
                                }
                                lowered_args.push(lowered_arg);
                                let cl_type: Option<ir::Type> = type_.into();
                                sig.params.push(AbiParam::new(cl_type.unwrap()));
                            }

                            return Ok(HirExpr {
                                type_: best_desc.sig.return_type.clone().unwrap_or(Type::Void),
                                kind: BIFCall(best_desc.link_name.clone(), sig, lowered_args),
                            });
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

                (
                    HirExprKind::Call(*func_id, lowered_args),
                    sig.return_type.clone().unwrap_or(Type::Void),
                )
            }
        };

        Ok(HirExpr { type_, kind })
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
            && !(rhs.type_ == Type::Int || rhs.type_ == Type::Float)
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

#[cfg(test)]
mod test {
    use parser::{
        ast::{ExprKind, StmtKind},
        spans::{Span, Spanned},
    };

    use crate::passes::hir::lowering::HIRLowerer;

    fn s<T>(node: T) -> Spanned<T> {
        Spanned {
            node,
            span: Span::DUMMY,
        }
    }

    #[test]
    fn non_declared_names_fail() {
        let expr = s(ExprKind::Name("a"));
        let mut tlowerer = HIRLowerer::new();
        assert!(tlowerer.lower_expr(expr).is_err());
    }

    #[test]
    fn if_must_have_boolean() {
        let stmt = s(StmtKind::If {
            cond: s(ExprKind::IntLiteral(0)),
            then: vec![], // Bodies don't matter here; we only care about the condition
            else_: vec![],
        });

        let mut lowerer = HIRLowerer::new();
        assert!(lowerer.lower_stmt(stmt).is_err());
    }

    #[test]
    fn while_must_have_boolean() {
        let stmt = s(StmtKind::While {
            cond: s(ExprKind::IntLiteral(0)),
            body: vec![], // Bodies don't matter here; we only care about the condition
        });

        let mut lowerer = HIRLowerer::new();
        assert!(lowerer.lower_stmt(stmt).is_err());
    }

    #[test]
    fn var_must_have_correct_type() {
        let stmt = s(StmtKind::VarDecl {
            name: "test",
            type_: Some("bool"),
            initializer: s(ExprKind::IntLiteral(0)),
        });
        let mut lowerer = HIRLowerer::new();
        assert!(lowerer.lower_stmt(stmt).is_err());
    }

    #[test]
    fn function_must_have_correct_params() {
        let program = parser::parse(
            r#"func test(a: int, b: int) -> int
            return a + b
func test2()
    return test()"#,
        )
        .unwrap();
        let mut lowerer = HIRLowerer::new();
        assert!(lowerer.lower_program("main", program).is_err());
    }
}
