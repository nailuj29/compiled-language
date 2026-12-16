use parser::ast::{
    BinOp, Expr,
    Stmt::{self, FunctionDecl},
};

use crate::scoping::ScopedMap;

/// A type the type checker can return
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    /// A 64-bit integer
    Int,
    /// A boolean
    Bool,
    /// A function
    Function(Vec<Type>, Option<Box<Type>>),
}

impl From<&str> for Type {
    fn from(value: &str) -> Self {
        match value {
            "int" => Type::Int,
            "bool" => Type::Bool,
            _ => unreachable!("Parser should not emit this"),
        }
    }
}

/// A struct to verify the type checking pass
pub struct TypeChecker<'src> {
    names: ScopedMap<&'src str, Type>,
    current_function: Option<Type>,
}

impl<'src> TypeChecker<'src> {
    /// Creates a new TypeChecker
    pub fn new() -> Self {
        Self {
            names: ScopedMap::new(),
            current_function: None,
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
            if let FunctionDecl {
                name,
                arg_types,
                return_type,
                ..
            } = decl
            {
                self.names.declare_value(
                    name,
                    Type::Function(
                        arg_types.iter().map(|typ| (*typ).into()).collect(),
                        return_type.map(|typ| Box::new(typ.into())),
                    ),
                );
            }
        }
    }

    /// Type checks a single statement, returning a unit if type checking succeeds
    /// TODO: actual error types
    fn check_stmt(self: &mut Self, stmt: &Stmt<'src>) -> Result<(), String> {
        match stmt {
            Stmt::Expr(expr) => {
                self.check_expr(expr)?;
            }
            Stmt::Return(expr) => {
                if let Some(Type::Function(_, ret)) = self.current_function.clone() {
                    if let Some(expr) = expr {
                        let type_ = self.check_expr(expr)?;
                        if Some(type_.clone()) != ret.clone().map(|e| *e) {
                            return Err(format!(
                                "Wrong return type, expected {:?}, got {:?}",
                                ret.clone(),
                                type_
                            ));
                        }
                    } else {
                        if ret != None {
                            return Err("Must return a value".to_string());
                        }
                    }
                }
            }
            Stmt::FunctionDecl {
                args,
                arg_types,
                body,
                name,
                ..
            } => {
                // For now, assume functions have been hoisted
                self.current_function = self.names.get_value(name).map(|e| e.clone());
                self.names.push_new_scope();
                for (arg, arg_type) in args.iter().zip(arg_types) {
                    self.names.declare_value(arg, (*arg_type).into());
                }

                for stmt in body {
                    self.check_stmt(stmt)?;
                }

                self.names.pop_scope();
                self.current_function = None;
            }
            Stmt::If { cond, then, else_ } => {
                let cond_type = self.check_expr(cond)?;
                if cond_type != Type::Bool {
                    return Err(format!(
                        "If statement condition must be a boolean. Got {:?}.",
                        cond_type
                    ));
                }

                self.names.push_new_scope();
                for stmt in then {
                    self.check_stmt(stmt)?;
                }
                self.names.pop_scope();

                self.names.push_new_scope();
                for stmt in else_ {
                    self.check_stmt(stmt)?;
                }
                self.names.pop_scope();
            }
            Stmt::VarDecl {
                name,
                type_,
                initializer,
            } => {
                let actual_type = self.check_expr(initializer)?;
                let expected_type: Option<Type> = type_.map(|parsed_type| parsed_type.into());

                if let Some(expected) = expected_type
                    && expected != actual_type
                {
                    return Err(format!(
                        "Variable type declaration incorrect. Expected {:?}, got {:?}",
                        expected, actual_type
                    ));
                }

                self.names.declare_value(name, actual_type);
            }
            Stmt::While { cond, body } => {
                let cond_type = self.check_expr(cond)?;
                if cond_type != Type::Bool {
                    return Err(format!(
                        "While loop condition must be a boolean. Got {:?}.",
                        cond_type
                    ));
                }

                self.names.push_new_scope();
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
    fn check_expr(self: &mut Self, expr: &Expr) -> Result<Type, String> {
        match expr {
            Expr::BinOp(lhs, op, rhs) => {
                let lhs_type = self.check_expr(lhs)?;
                let rhs_type = self.check_expr(rhs)?;
                match op {
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => {
                        if lhs_type != rhs_type && lhs_type != Type::Int {
                            Err(format!(
                                "Can only perform arithmetic operations on numbers, got {:?} and {:?}.",
                                lhs_type, rhs_type
                            ))
                        } else {
                            Ok(lhs_type)
                        }
                    }
                    BinOp::Eq | BinOp::Ne => {
                        if lhs_type != rhs_type && lhs_type != Type::Int {
                            Err(format!(
                                "Can only perform equality operations on numbers, got {:?} and {:?}.",
                                lhs_type, rhs_type
                            ))
                        } else {
                            Ok(Type::Bool)
                        }
                    }
                    BinOp::Ge | BinOp::Gt | BinOp::Le | BinOp::Lt => {
                        if lhs_type != rhs_type {
                            Err(format!(
                                "Can only perform comparison operations on matching types, got {:?} and {:?}.",
                                lhs_type, rhs_type
                            ))
                        } else {
                            Ok(Type::Bool)
                        }
                    }
                }
            }
            Expr::Name(name) => {
                if let Some(typ) = self.names.get_value(name) {
                    Ok(typ.clone())
                } else {
                    Err(format!("Name {name} not found."))?
                }
            }
            Expr::UnaryNegate(rhs) => {
                let rhs_type = self.check_expr(rhs)?;
                if rhs_type != Type::Int {
                    Err(format!(
                        "Can only perform negation on numbers, got {:?}.",
                        rhs_type
                    ))
                } else {
                    Ok(Type::Int)
                }
            }
            Expr::IntLiteral(_) => Ok(Type::Int),
            Expr::BoolLiteral(_) => Ok(Type::Bool),
            Expr::Assignment(name, rhs) => {
                let typ = self.check_expr(rhs)?;
                if let Some(expected) = self.names.get_value(name) {
                    if *expected != typ {
                        return Err(format!(
                            "Variable type incorrect. Expected {:?}, got {:?}",
                            expected, typ
                        ));
                    }
                } else {
                    return Err(format!("Unknown variable {name}"));
                }

                Ok(typ)
            }
        }
    }
}

#[cfg(test)]
mod test {
    use parser::ast::{Expr, Stmt};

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

    #[test]
    fn if_must_have_boolean() {
        let stmt = Stmt::If {
            cond: Expr::IntLiteral(0),
            then: vec![], // Bodies don't matter here; we only care about the condition
            else_: vec![],
        };

        let mut type_checker = TypeChecker::new();
        let type_check_result = type_checker.check_stmt(&stmt);

        if let Err(message) = type_check_result {
            assert_eq!(
                message,
                "If statement condition must be a boolean. Got Int.".to_string()
            );
        } else {
            panic!("Type check succeeded");
        }
    }

    #[test]
    fn while_must_have_boolean() {
        let stmt = Stmt::While {
            cond: Expr::IntLiteral(0),
            body: vec![], // Bodies don't matter here; we only care about the condition
        };

        let mut type_checker = TypeChecker::new();
        let type_check_result = type_checker.check_stmt(&stmt);

        if let Err(message) = type_check_result {
            assert_eq!(
                message,
                "While loop condition must be a boolean. Got Int.".to_string()
            );
        } else {
            panic!("Type check succeeded");
        }
    }

    #[test]
    fn var_must_have_correct_type() {
        let stmt = Stmt::VarDecl {
            name: "test",
            type_: Some("bool"),
            initializer: Expr::IntLiteral(0),
        };
        let mut type_chcker = TypeChecker::new();
        let type_check_result = type_chcker.check_stmt(&stmt);

        if let Err(message) = type_check_result {
            assert_eq!(
                message,
                "Variable type declaration incorrect. Expected Bool, got Int".to_string()
            );
        } else {
            panic!("Type check succeeded");
        }
    }
}
