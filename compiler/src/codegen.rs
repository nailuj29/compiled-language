mod declarations;

use std::{fs::File, io::Write};

use cranelift::{
    codegen::{
        Context,
        ir::{AbiParam, InstBuilder, UserFuncName, Value, types},
        settings::{self, Configurable},
    },
    frontend::{FunctionBuilder, FunctionBuilderContext, Variable},
    object::{ObjectBuilder, ObjectModule},
};
use cranelift_module::{Linkage, Module};
use parser::ast::{BinOp, Expr, Stmt};

use crate::{codegen::declarations::DeclaredFunc, scoping::ScopedMap};

pub struct Compiler<'src> {
    builder_context: FunctionBuilderContext,
    ctx: Context,
    module: ObjectModule,
    variables: ScopedMap<&'src str, Variable>,
    functions: ScopedMap<&'src str, DeclaredFunc>,
}

impl<'src> Compiler<'src> {
    pub fn new() -> Self {
        let mut flag_builder = settings::builder();
        flag_builder.set("use_colocated_libcalls", "false").unwrap();
        flag_builder.set("is_pic", "false").unwrap();
        let isa_builder = cranelift_native::builder().unwrap_or_else(|msg| {
            panic!("Host machine not supported: {}", msg);
        });
        let isa = isa_builder
            .finish(settings::Flags::new(flag_builder))
            .unwrap();
        let builder = ObjectBuilder::new(isa, "test", cranelift_module::default_libcall_names());

        let module = ObjectModule::new(builder.unwrap());

        Self {
            builder_context: FunctionBuilderContext::new(),
            ctx: module.make_context(),
            module,
            variables: ScopedMap::new(),
            functions: ScopedMap::new(),
        }
    }

    fn declare(&mut self, decl: &Stmt<'src>) {
        match decl {
            Stmt::FunctionDecl {
                name,
                return_type,
                arg_types,
                ..
            } => {
                let mut sig = self.module.make_signature();
                for typ in arg_types {
                    match *typ {
                        "int" => {
                            sig.params.push(AbiParam::new(types::I64));
                        }
                        _ => unreachable!("Compiler cannot emit types that don't exist"),
                    }
                }

                match return_type {
                    Some("int") => {
                        sig.returns.push(AbiParam::new(types::I64));
                    }
                    None => (),
                    _ => unreachable!("Compiler cannot emit types that don't exist"),
                }

                // TODO: handle this error
                let func_id = self
                    .module
                    .declare_function(name, Linkage::Export, &sig)
                    .unwrap();

                let declared_func = DeclaredFunc { id: func_id, sig };

                self.functions.declare_value(name, declared_func);
            }
            _ => unreachable!("Parser should not output top-level non-declarations"),
        }
    }

    pub fn define(&mut self, decl: &Stmt<'src>) {
        self.variables.push_new_scope();
        self.functions.push_new_scope();

        match decl {
            Stmt::FunctionDecl {
                name,
                arg_types,
                args,
                body,
                ..
            } => {
                self.ctx.clear();
                self.ctx.func.name = UserFuncName::testcase(name);
                let declared_func = self.functions.get_value(name).unwrap(); // Will always be declared
                let func_id = declared_func.id;
                self.ctx.func.signature = declared_func.sig.clone();

                let builder = FunctionBuilder::new(&mut self.ctx.func, &mut self.builder_context);
                let mut translator = FunctionTranslator {
                    builder,
                    module: &mut self.module,
                    variables: &mut self.variables,
                    functions: &mut self.functions,
                };

                let entry = translator.builder.create_block();

                translator
                    .builder
                    .append_block_params_for_function_params(entry);

                translator.builder.switch_to_block(entry);

                translator.builder.seal_block(entry);

                for (i, (arg, arg_type)) in args.iter().zip(arg_types).enumerate() {
                    let val = translator.builder.block_params(entry)[i];
                    let var = translator.builder.declare_var(match *arg_type {
                        "int" => types::I64,
                        _ => unreachable!("Invalid type"),
                    });

                    translator.builder.def_var(var, val);
                    translator.variables.declare_value(arg, var);
                }

                for stmt in body {
                    translator.compile_stmt(stmt);
                }

                translator
                    .builder
                    .finalize(translator.module.target_config());

                self.module.define_function(func_id, &mut self.ctx).unwrap();

                println!("{}", self.ctx.func.display());
            }
            _ => unreachable!("Parser should not output top-level non-declarations"),
        }
    }

    pub fn compile_program(&mut self, parsed_program: Vec<Stmt<'src>>) {
        for decl in &parsed_program {
            self.declare(decl);
        }

        for decl in &parsed_program {
            self.define(decl);
        }
    }

    pub fn emit_object(self, path: &str) {
        let obj = self.module.finish();
        let bytes = obj.emit().unwrap();
        let mut file = File::create(path).unwrap();
        file.write_all(bytes.as_slice()).unwrap();
    }
}

struct FunctionTranslator<'a, 'src> {
    builder: FunctionBuilder<'a>,
    #[allow(dead_code)]
    module: &'a mut ObjectModule,
    variables: &'a mut ScopedMap<&'src str, Variable>,
    #[allow(dead_code)]
    functions: &'a mut ScopedMap<&'src str, DeclaredFunc>,
}

impl<'a, 'src> FunctionTranslator<'a, 'src> {
    fn compile_stmt(&mut self, stmt: &Stmt<'src>) {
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
