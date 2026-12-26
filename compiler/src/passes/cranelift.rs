mod declarations;
mod translator;

use std::{fs::File, io::Write};

use cranelift::{
    codegen::{
        Context,
        ir::{self, AbiParam, InstBuilder, UserFuncName, types},
        settings::{self, Configurable},
    },
    frontend::{FunctionBuilder, FunctionBuilderContext},
    object::{ObjectBuilder, ObjectModule},
};
use cranelift_module::{DataDescription, DataId, Linkage, Module};

use crate::passes::{
    cranelift::{declarations::DeclaredFunc, translator::FunctionTranslator},
    hir::types::{Decl, Function, Global, HirExprKind, Program, Type},
};

/// Compliles the program provided to it, emitting its results as an object file
pub struct Compiler {
    builder_context: FunctionBuilderContext,
    ctx: Context,
    module: ObjectModule,
    globals: Vec<DataId>,
    functions: Vec<DeclaredFunc>,
}

impl Compiler {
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
            globals: vec![],
            functions: vec![],
        }
    }

    /// Declares a function or global variable, saving the relevant metadata in the correct field
    fn declare(&mut self, decl: Decl) {
        match decl {
            Decl::Global(Global {
                sym_name,
                initializer,
                ..
            }) => {
                let data_id = self
                    .module
                    .declare_data(&sym_name, Linkage::Export, true, false)
                    .unwrap();
                let mut data_desc = DataDescription::new();

                match initializer.kind {
                    HirExprKind::IntLiteral(n) => {
                        data_desc.define(n.to_ne_bytes().into());
                        data_desc.set_align(8);
                    }
                    HirExprKind::BoolLiteral(b) => {
                        data_desc.define((if b { 1u8 } else { 0u8 }).to_ne_bytes().into());
                    }
                    _ => panic!("Non-literal expression are not allowed here for now."),
                }

                self.module.define_data(data_id, &data_desc).unwrap();

                self.globals.push(data_id);
            }
            Decl::Func(Function {
                name,
                return_type,
                params,
                locals,
                ..
            }) => {
                let ptr_type = self.module.target_config().pointer_type();

                let mut sig = self.module.make_signature();
                for param in params {
                    let type_ = locals[param.0].type_.clone();
                    match type_ {
                        Type::Int => {
                            sig.params.push(AbiParam::new(types::I64));
                        }
                        Type::Float => {
                            sig.params.push(AbiParam::new(types::F64));
                        }
                        Type::Bool => {
                            sig.params.push(AbiParam::new(types::I8));
                        }
                        Type::String => {
                            sig.params.push(AbiParam::new(ptr_type));
                        }
                        _ => unreachable!(
                            "Compiler cannot emit types that can't be used in this context"
                        ),
                    }
                }

                match return_type {
                    Type::Int => {
                        sig.returns.push(AbiParam::new(types::I64));
                    }
                    Type::Bool => {
                        sig.returns.push(AbiParam::new(types::I8));
                    }
                    Type::Float => {
                        sig.returns.push(AbiParam::new(types::F64));
                    }
                    Type::Void => (),
                    Type::String => {
                        sig.returns.push(AbiParam::new(ptr_type));
                    }
                    _ => unreachable!(
                        "Compiler cannot emit types that can't be used in this context"
                    ),
                }

                // TODO: handle this error
                let func_id = self
                    .module
                    .declare_function(&name, Linkage::Export, &sig)
                    .unwrap();

                let declared_func = DeclaredFunc { id: func_id, sig };

                self.functions.push(declared_func);
            }
        }
    }

    /// Defines a function, emitting its code into the module
    pub fn define_function(&mut self, func: Function) {
        let mut variables = vec![];

        self.ctx.clear();
        self.ctx.func.name = UserFuncName::testcase(func.name.clone());
        let declared_func = self.functions[func.id.0].clone(); // Will always be declared
        self.ctx.func.signature = declared_func.sig.clone();

        let builder = FunctionBuilder::new(&mut self.ctx.func, &mut self.builder_context);
        let mut translator = FunctionTranslator::new(
            builder,
            &mut self.module,
            &mut variables,
            &mut self.globals,
            &self.functions,
        );

        let entry = translator.builder.create_block();

        translator
            .builder
            .append_block_params_for_function_params(entry);

        translator.builder.switch_to_block(entry);

        translator.builder.seal_block(entry);

        for (i, local) in func.locals.clone().iter().enumerate() {
            let type_: Option<ir::Type> = local.type_.clone().into();
            let var = translator.builder.declare_var(type_.unwrap());

            if i < func.params.len() {
                translator
                    .builder
                    .def_var(var, translator.builder.block_params(entry)[i]);
            }
            translator.variables.push(var);
        }

        for stmt in func.body.stmts {
            translator.compile_stmt(stmt);
        }

        if func.return_type == Type::Void {
            translator.builder.ins().return_(&[]);
        }

        translator
            .builder
            .finalize(translator.module.target_config());

        self.module
            .define_function(declared_func.id, &mut self.ctx)
            .unwrap();

        #[cfg(debug_assertions)]
        eprintln!(
            "GENERATED CLIF:\n\n{}\n==========\n\n",
            self.ctx.func.display()
        );
    }

    /// Compiles an entire program, and all its functions
    pub fn compile_program(&mut self, program: Program) {
        for global in program.globals.clone() {
            self.declare(Decl::Global(global));
        }

        for func in program.functions.clone() {
            self.declare(Decl::Func(func));
        }

        for func in program.functions {
            self.define_function(func);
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
