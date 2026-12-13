use compiler::{Compiler, TypeChecker};

fn main() {
    let code = r#"func add(a: int, b: int) -> int
    return a + b"#;

    let ast = parser::parse(code).unwrap();

    let mut tc = TypeChecker::new();

    for stmt in &ast {
        tc.check_stmt(stmt).unwrap();
    }

    let mut compiler = Compiler::new();
    compiler.compile_program(ast);
    compiler.emit_object("add.o");
}
