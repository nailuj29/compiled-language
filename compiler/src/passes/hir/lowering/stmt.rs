use parser::{
    ast::{Expr, ExprKind, Stmt, StmtKind},
    spans::Spanned,
};

use crate::{
    CompileError, HIRLowerer,
    passes::hir::types::{
        AssignLhs, GlobalId, HirBlock, HirExpr, HirExprKind, HirStmt, LocalId, Type,
    },
};

impl HIRLowerer {
    /// Lowers a group of AST statements into an HirBlock
    pub(super) fn lower_block(&mut self, block: Vec<Stmt>) -> Result<HirBlock, CompileError> {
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
    pub(super) fn lower_stmt(&mut self, stmt: Stmt) -> Result<HirStmt, CompileError> {
        let res = match stmt.node {
            StmtKind::Assignment(name, op, rhs) => {
                let lhs = match self.find_name(&name) {
                    Some(lhs) => lhs,
                    None => {
                        return Err(CompileError {
                            location: stmt.span,
                            message: "Undefined name".to_string(),
                        });
                    }
                };
                let type_ = match lhs {
                    AssignLhs::Global(GlobalId(gid)) => self.global_types[gid].clone(),
                    AssignLhs::Local(LocalId(lid)) => self.locals[lid].type_.clone(),
                };

                let expr = match op.clone().map(|op| op.node) {
                    Some(bin_op) => {
                        let (kind, type_) = self.lower_binop(
                            op.clone().unwrap().span,
                            Box::new(Expr {
                                node: ExprKind::Name(name),
                                span: stmt.span,
                            }),
                            Spanned {
                                span: op.unwrap().span,
                                node: bin_op,
                            },
                            Box::new(rhs),
                        )?;
                        HirExpr { type_, kind }
                    }
                    None => self.lower_expr(rhs.clone())?,
                };
                if expr.type_ != type_ {
                    return Err(CompileError {
                        location: stmt.span,
                        message: "Invalid type for assignment".to_string(),
                    });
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
                if !type_.map_or(true, |ty| init.type_ == ty.node.into()) {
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
                let lowered_expr = expr.clone().map(|x| self.lower_expr(x)).transpose()?;

                if lowered_expr.clone().map(|e| e.type_).unwrap_or(Type::Void) != self.active_return
                {
                    return Err(CompileError {
                        location: expr.map(|e| e.span).unwrap_or(stmt.span),
                        message: "Incorrect return type".to_string(),
                    });
                }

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
}
