use compiler::{Compiler, TypeChecker};

fn main() {
    let code = r#"func max(a: int, b: int) -> int
    var ret: int = 0
    if a > b
        ret = a
    else
        ret = b
    return ret"#;

    let ast = parser::parse(code).unwrap();

    let mut tc = TypeChecker::new();

    tc.check_program(ast.clone()).unwrap();

    let mut compiler = Compiler::new();
    compiler.compile_program(ast);
    compiler.emit_object("max.o");
}
