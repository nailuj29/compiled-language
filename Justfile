[working-directory: 'runtime']
runtime:
    zig build

example name *args: runtime
    cargo run -- run examples/{{name}}.code {{args}}
