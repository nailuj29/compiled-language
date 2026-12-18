mod declarations;
mod translator;

use std::{fs::File, io::Write};

use cranelift::{
    codegen::{
        Context,
        ir::{AbiParam, InstBuilder, UserFuncName, types},
        settings::{self, Configurable},
    },
    frontend::{FunctionBuilder, FunctionBuilderContext},
    object::{ObjectBuilder, ObjectModule},
};
use cranelift_module::{DataDescription, Linkage, Module};
use parser::ast::{Expr, Stmt};

use crate::{
    passes::cranelift::{
        declarations::{DeclaredFunc, DeclaredVariable},
        translator::FunctionTranslator,
    },
    scoping::ScopedMap,
};

/// Compliles the program provided to it, emitting its results as an object file
pub struct Compiler<'src> {
    builder_context: FunctionBuilderContext,
    ctx: Context,
    module: ObjectModule,
    variables: ScopedMap<&'src str, DeclaredVariable>,
    functions: ScopedMap<&'src str, DeclaredFunc>,
}

impl<'src> Compiler<'src> {
    /// Creates a new compiler with sensible defaults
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

    /// Declares a function, saving its metadata in the self.functions
    fn declare(&mut self, decl: &Stmt<'src>) {
        match decl {
            Stmt::VarDecl {
                name, initializer, ..
            } => {
                let data_id = self
                    .module
                    .declare_data(name, Linkage::Export, true, false)
                    .unwrap();
                let mut data_desc = DataDescription::new();

                let type_ = match initializer {
                    Expr::IntLiteral(n) => {
                        data_desc.define(n.to_ne_bytes().into());
                        data_desc.set_align(8);
                        types::I64
                    }
                    Expr::BoolLiteral(b) => {
                        data_desc.define((if *b { 1u8 } else { 0u8 }).to_ne_bytes().into());
                        types::I8
                    }
                    _ => panic!("Non-literal expression are not allowed here for now."),
                };

                self.module.define_data(data_id, &data_desc).unwrap();

                self.variables
                    .declare_value(name, DeclaredVariable::Global(data_id, type_.into()));
            }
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
                        "bool" => {
                            sig.params.push(AbiParam::new(types::I8));
                        }
                        _ => unreachable!("Compiler cannot emit types that don't exist"),
                    }
                }

                match return_type {
                    Some("int") => {
                        sig.returns.push(AbiParam::new(types::I64));
                    }
                    Some("bool") => {
                        sig.returns.push(AbiParam::new(types::I8));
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

    /// Defines a function, emitting its code into the module
    pub fn define(&mut self, decl: &Stmt<'src>) {
        self.variables.push_new_scope();
        self.functions.push_new_scope();

        match decl {
            Stmt::VarDecl { .. } => {} // Later, add arbitrary exprs to the initialization code
            Stmt::FunctionDecl {
                name,
                arg_types,
                args,
                body,
                return_type,
            } => {
                self.ctx.clear();
                self.ctx.func.name = UserFuncName::testcase(name);
                let declared_func = self.functions.get_value(name).unwrap(); // Will always be declared
                let func_id = declared_func.id;
                self.ctx.func.signature = declared_func.sig.clone();

                let builder = FunctionBuilder::new(&mut self.ctx.func, &mut self.builder_context);
                let mut translator = FunctionTranslator::new(
                    builder,
                    &mut self.module,
                    &mut self.variables,
                    &mut self.functions,
                );

                let entry = translator.builder.create_block();

                translator
                    .builder
                    .append_block_params_for_function_params(entry);

                translator.builder.switch_to_block(entry);

                translator.builder.seal_block(entry);

                translator.variables.push_new_scope();

                for (i, (arg, arg_type)) in args.iter().zip(arg_types).enumerate() {
                    let val = translator.builder.block_params(entry)[i];
                    let var = translator.builder.declare_var(match *arg_type {
                        "int" => types::I64,
                        "bool" => types::I8,
                        _ => unreachable!("Invalid type"),
                    });

                    translator.builder.def_var(var, val);
                    translator
                        .variables
                        .declare_value(arg, DeclaredVariable::Local(var));
                }

                for stmt in body {
                    translator.compile_stmt(stmt);
                }

                if *return_type == None {
                    translator.builder.ins().return_(&[]);
                }

                translator.variables.pop_scope();

                translator
                    .builder
                    .finalize(translator.module.target_config());

                self.module.define_function(func_id, &mut self.ctx).unwrap();

                #[cfg(debug_assertions)]
                println!(
                    "GENERATED CLIF:\n\n{}\n==========\n\n",
                    self.ctx.func.display()
                );
            }
            _ => unreachable!("Parser should not output top-level non-declarations"),
        }
    }

    /// Compiles an entire program, and all its functions
    pub fn compile_program(&mut self, parsed_program: Vec<Stmt<'src>>) {
        for decl in &parsed_program {
            self.declare(decl);
        }

        for decl in &parsed_program {
            self.define(decl);
        }
    }

    /// Emits an object file
    pub fn emit_object(self, path: &str) {
        let obj = self.module.finish();
        let bytes = obj.emit().unwrap();
        let mut file = File::create(path).unwrap();
        file.write_all(bytes.as_slice()).unwrap();
    }
}
