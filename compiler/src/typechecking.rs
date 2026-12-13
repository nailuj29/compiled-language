use parser::ast::{
    Expr,
    Stmt::{self, FunctionDecl},
};

use crate::scoping::ScopedMap;

/// A struct to verify the type checking pass
pub struct TypeChecker<'src> {
    functions: ScopedMap<&'src str, Stmt<'src>>,
    names: ScopedMap<&'src str, &'src str>,
}

impl<'src> TypeChecker<'src> {
    /// Creates a new TypeChecker
    pub fn new() -> Self {
        Self {
            functions: ScopedMap::new(),
            names: ScopedMap::new(),
        }
    }

    /// Type-checks an entire program
    pub fn check_program(self: &mut Self, program: Vec<Stmt<'src>>) -> Result<(), String> {
        self.hoist_functions(program.clone());

        for stmt in program {
            self.check_stmt(&stmt)?;
        }

        Ok(())
    }

    /// Hoists all declared functions, so they can be visible in the global scope.
    fn hoist_functions(self: &mut Self, program: Vec<Stmt<'src>>) {
        for decl in program {
            if let FunctionDecl { name, .. } = decl {
                self.functions.declare_value(name, decl.clone());
            }
        }
    }

    /// Type checks a single statement, returning a unit if type checking succeeds
    /// TODO: actual error types
    fn check_stmt(self: &mut Self, stmt: &Stmt<'src>) -> Result<(), String> {
        match stmt {
            Stmt::ExprStmt(expr) => self.check_expr(expr)?,
            Stmt::ReturnStmt(expr) => self.check_expr(expr)?,
            Stmt::FunctionDecl {
                args,
                arg_types,
                body,
                ..
            } => {
                // For now, assume functions have been hoisted
                self.names.push_new_scope();
                for (arg, arg_type) in args.iter().zip(arg_types) {
                    self.names.declare_value(arg, arg_type);
                }

                for stmt in body {
                    self.check_stmt(stmt)?;
                }

                self.names.pop_scope();
            }
        }
        Ok(())
    }

    /// Type checks a single statement, returning a unit if type checking succeeds
    /// TODO: actual error types
    fn check_expr(self: &mut Self, expr: &Expr) -> Result<(), String> {
        match expr {
            Expr::BinOp(lhs, _, rhs) => {
                self.check_expr(lhs)?;
                self.check_expr(rhs)?;
            }
            Expr::Name(name) => {
                if let Some(_) = self.names.get_value(name) {
                    // Nothing to check
                } else if let Some(_) = self.functions.get_value(name) {
                    // Nothing to check
                } else {
                    Err(format!("Name {} not found.", name).to_string())?
                }
            }
            Expr::UnaryNegate(rhs) => self.check_expr(rhs)?,
            _ => {}
        }

        Ok(())
    }
}

#[cfg(test)]
mod test {
    use parser::ast::Expr;

    use crate::typechecking::TypeChecker;

    #[test]
    fn non_declared_names_fail() {
        let expr = Expr::Name("a");
        let mut type_checker = TypeChecker::new();
        let type_check_result = type_checker.check_expr(&expr);

        if let Err(message) = type_check_result {
            assert_eq!(message, "Name a not found.".to_string());
        } else {
            panic!("Type check succeeded");
        }
    }
}
