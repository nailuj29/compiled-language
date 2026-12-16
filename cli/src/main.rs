use std::{fs, path::PathBuf};

use clap::{Parser, Subcommand};
use compiler::{Compiler, TypeChecker};

#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Builds a single file and its dependencies
    Build {
        /// The source code file
        file: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Build { file } => {
            let bytes = fs::read(&file).unwrap();
            let code = str::from_utf8(&bytes).unwrap();
            let ast = parser::parse(code).unwrap();

            let mut tc = TypeChecker::new();

            tc.check_program(ast.clone()).unwrap();

            let mut compiler = Compiler::new();
            compiler.compile_program(ast);
            let file_name = file.iter().last().unwrap();
            let real_name = file_name.to_str().unwrap().split(".").next().unwrap();
            compiler.emit_object(&(real_name.to_owned() + ".o"));
        }
    }
}
