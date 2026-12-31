use std::{
    fs,
    path::PathBuf,
    process::{Command, exit},
};

use ariadne::{Color, Label, Report, Source};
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
            Command::new(format!("./{}", exe.clone())).status().unwrap();

            Command::new("rm")
                .arg(&(exe.to_owned() + ".o"))
                .arg(exe)
                .output()
                .unwrap();
        }
    }
}

fn build_file(file: PathBuf, rt_path: String) -> String {
    let file_name = file.iter().last().unwrap().to_str().unwrap();
    let bytes = match fs::read(&file) {
        Ok(bytes) => bytes,
        _ => {
            Report::build(ariadne::ReportKind::Error, (file_name, 0..0))
                .with_message(format!("File {file_name} does not exist"))
                .finish()
                .eprint((file_name, Source::from("")))
                .unwrap();
            exit(1)
        }
    };
    let code = str::from_utf8(&bytes).unwrap();
    let ast = parser::parse(code).unwrap();

    let mut lowerer = HIRLowerer::new();

    let real_name = file_name.split(".").next().unwrap();
    let lowerer_result = lowerer.lower_program(real_name, ast);
    match lowerer_result {
        Ok(hir) => {
            let mut compiler = Compiler::new();
            compiler.compile_program(hir);
            let obj = &(real_name.to_owned() + ".o");
            compiler.emit_object(obj);

            let mut link_cmd = if cfg!(debug_assertions) {
                let mut cmd = Command::new("zig");
                cmd.arg("ld.lld");
                cmd
            } else {
                Command::new("ld")
            };
            let link_result = link_cmd
                .args([
                    "-no-pie",
                    "-static",
                    obj,
                    &format!("{rt_path}/init.o"),
                    "-lgaggle",
                    &format!("-L{rt_path}/lib"),
                    "-o",
                    real_name,
                ])
                .output()
                .unwrap();
            if !link_result.status.success() {
                let stderr = String::from_utf8_lossy(&link_result.stderr);
                eprintln!("Linker error: {stderr}");
                exit(1);
            }

            real_name.to_string()
        }
        Err(compile_err) => {
            Report::build(
                ariadne::ReportKind::Error,
                (
                    file_name,
                    compile_err.location.start..compile_err.location.end,
                ),
            )
            .with_label(
                Label::new((
                    file_name,
                    compile_err.location.start..compile_err.location.end,
                ))
                .with_message(compile_err.message)
                .with_color(Color::Red),
            )
            .finish()
            .eprint((file_name, Source::from(code)))
            .unwrap();
            exit(1);
        }
    }
}
