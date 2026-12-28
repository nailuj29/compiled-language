use parser::spans::Span;

#[derive(Debug)]
pub struct CompileError {
    pub location: Span,
    pub message: String,
}
