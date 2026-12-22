use std::{fs, path::PathBuf, process::Command};

use clap::{Parser, Subcommand};
use compiler::{Compiler, HIRLowerer};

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
        /// The path to the runtime
        #[arg(long, default_value = "./runtime/zig-out")]
        rt_path: String,
    },
    /// Runs a single file
    Run {
        /// The source code file
        file: PathBuf,
        /// The path to the runtime
        #[arg(long, default_value = "./runtime/zig-out")]
        rt_path: String,
    },
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Build { file, rt_path } => {
            build_file(file, rt_path);
        }
        Commands::Run { file, rt_path } => {
            let exe = build_file(file, rt_path);
            let run_output = Command::new(format!("./{}", exe.clone())).output().unwrap();
            if run_output.status.success() {
                let stdout = String::from_utf8_lossy(&run_output.stdout);
                println!("{}", stdout.trim());
            }

            Command::new("rm")
                .arg(&(exe.to_owned() + ".o"))
                .arg(exe)
                .output()
                .unwrap();
        }
    }
}

fn build_file(file: PathBuf, rt_path: String) -> String {
    let bytes = fs::read(&file).unwrap();
    let code = str::from_utf8(&bytes).unwrap();
    let ast = parser::parse(code).unwrap();

    let mut lowerer = HIRLowerer::new();

    let file_name = file.iter().last().unwrap();
    let real_name = file_name.to_str().unwrap().split(".").next().unwrap();
    let hir = lowerer.lower_program(real_name, ast);

    let mut compiler = Compiler::new();
    compiler.compile_program(hir);
    let obj = &(real_name.to_owned() + ".o");
    compiler.emit_object(obj);

    let link_result = Command::new("ld")
        .args([
            "-no-pie",
            "-static",
            obj,
            &format!("{rt_path}/init.o"),
            "-lrt",
            &format!("-L{rt_path}/lib"),
            "-o",
            real_name,
        ])
        .output()
        .unwrap();
    if !link_result.status.success() {
        let stderr = String::from_utf8_lossy(&link_result.stderr);
        eprintln!("Linker error: {stderr}");
    }

    real_name.to_string()
}
