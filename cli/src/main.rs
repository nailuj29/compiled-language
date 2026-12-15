use compiler::{Compiler, TypeChecker};

fn main() {
    let code = r#"func max(a: int, b: int) -> int
    if a > b
        return a
    else
        return b"#;

    let ast = parser::parse(code).unwrap();

    let mut tc = TypeChecker::new();

    tc.check_program(ast.clone()).unwrap();

    let mut compiler = Compiler::new();
    compiler.compile_program(ast);
}
