alias run := example
alias build := build_example

# Builds the runtime
[working-directory: 'runtime']
runtime:
    zig build

# Runs an example using the CLI's `run` command
example name *args: runtime
    cargo run -- run examples/{{name}}.code {{args}}

# Builds an example using the CLI's `build` command
build_example name *args: runtime
    cargo run -- build examples/{{name}}.code {{args}}
