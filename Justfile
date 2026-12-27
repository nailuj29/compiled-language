alias run := example
alias build := build_example

[working-directory: 'runtime']
runtime:
    zig build

example name *args: runtime
    cargo run -- run examples/{{name}}.code {{args}}

build_example name *args: runtime
    cargo run -- build examples/{{name}}.code {{args}}
