use std::collections::HashMap;

use parser::ast::{Stmt, StmtKind};

use crate::{CompileError, passes::hir::types::*, scoping::ScopedMap};

mod expr;
mod stmt;

/// A struct of the required data to lower a program from an AST to HIR.
pub struct HIRLowerer {
    scopes: ScopedMap<String, LocalId>,
    locals: Vec<Local>,

    globals: HashMap<String, GlobalId>,
    pub global_types: Vec<Type>,

    functions: HashMap<String, Vec<(FuncSig, FuncId)>>,
    pub function_sigs: Vec<FuncSig>,
    active_return: Type,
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
            active_return: Type::Void,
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
    fn next_global_id(&mut self, name: String) -> GlobalId {
        let id = GlobalId(self.global_types.len());

        self.globals.insert(name, id);

        id
    }

    /// Gets the next global ID and declares it in the functions map.
    fn next_func_id(&mut self, name: String, sig: FuncSig) -> FuncId {
        let id = FuncId(self.function_sigs.len());

        if self.functions.contains_key(&name) {
            let id_vec = self.functions.get_mut(&name).unwrap();
            id_vec.push((sig.clone(), id));
        } else {
            self.functions.insert(name, vec![(sig.clone(), id)]);
        }

        self.function_sigs.push(sig);

        id
    }

    /// Gets the next local ID and declares it in the locals vector and the scoped map.
    fn next_local_id(&mut self, name: String, type_: Type) -> LocalId {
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
                    let param_types = arg_types.iter().map(|ty| ty.into()).collect();
                    let return_type = return_type.map(|ty| ty.into());
                    let sig = FuncSig {
                        param_types,
                        return_type,
                    };
                    self.next_func_id(name, sig);
                }
                StmtKind::VarDecl { name, type_, .. } => {
                    self.next_global_id(name);
                    self.global_types
                        .push(type_.map(|ty| ty.into()).unwrap_or(Type::Void)); // Void indicates the global has not yet recieved a type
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
                    self.active_return = return_type
                        .clone()
                        .map(|ty| ty.into())
                        .unwrap_or(Type::Void);
                    for (arg, type_) in args.clone().iter().zip(arg_types.clone()) {
                        self.next_local_id(arg.clone(), type_.into());
                    }
                    let body = self.lower_block(body)?;
                    let sig = FuncSig {
                        param_types: arg_types.iter().map(|ty| ty.into()).collect(),
                        return_type: return_type.clone().map(|ty| ty.into()),
                    };
                    functions.push(Function {
                        id: self
                            .functions
                            .get(&name)
                            .unwrap()
                            .iter()
                            .filter(|(s, _)| *s == sig)
                            .next()
                            .unwrap()
                            .1,
                        name: if name == "main" {
                            "__entry".to_string()
                        } else {
                            self.mangle(mod_name, &name, sig)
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
                    let id = self.globals.get(&name).copied().unwrap();
                    if self.global_types[id.0] == Type::Void {
                        self.global_types[id.0] = initializer.clone().type_;
                    }

                    if self.global_types[id.0] != initializer.clone().type_ {
                        return Err(CompileError {
                            location: decl.span,
                            message: "Type mismatch for global".to_string(),
                        });
                    }

                    let global = Global {
                        sym_name: name.to_string(),
                        id,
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

    /// Finds a name that has been used, returning its AssignLhs
    fn find_name(&mut self, name: &str) -> Option<AssignLhs> {
        if let Some(lid) = self.scopes.get_copied(name) {
            Some(AssignLhs::Local(lid))
        } else {
            self.globals.get(name).copied().map(AssignLhs::Global)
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
        let expr = s(ExprKind::Name("a".to_string()));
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
            name: "test".to_string(),
            type_: Some("bool".to_string()),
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
