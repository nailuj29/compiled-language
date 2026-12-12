use std::collections::HashMap;

mod declarations;

use cranelift::{
    codegen::{
        Context,
        ir::{AbiParam, types},
        settings::{self, Configurable},
    },
    frontend::{FunctionBuilder, FunctionBuilderContext, Variable},
    object::{ObjectBuilder, ObjectModule},
};
use cranelift_module::{FuncId, Linkage, Module};
use parser::{Rule::func, ast::Stmt};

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

    fn declare(self: &mut Self, decl: &Stmt<'src>) {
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
                    .declare_function(name, Linkage::Local, &sig)
                    .unwrap();

                let declared_func = DeclaredFunc { id: func_id, sig };

                self.functions.declare_value(name, declared_func);
            }
            _ => unreachable!("Parser should not output top-level non-declarations"),
        }
    }

    pub fn define(self: &mut Self, decl: &Stmt<'src>) {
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
                let declared_func = self.functions.get_value(name).unwrap(); // Will always be declared
                self.ctx.func.signature = declared_func.sig.clone();

                self.builder_context = FunctionBuilderContext::new();
                let mut builder =
                    FunctionBuilder::new(&mut self.ctx.func, &mut self.builder_context);
            }
            _ => unreachable!("Parser should not output top-level non-declarations"),
        }
    }

    pub fn compile_program(self: &mut Self, parsed_program: Vec<Stmt<'src>>) {
        for decl in &parsed_program {
            self.declare(decl);
        }

        for decl in &parsed_program {
            self.define(decl);
        }
    }
}
