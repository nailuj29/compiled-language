const builtin = @import("builtin");

extern fn __rt_entry_linux(sp: [*]usize) callconv(.c) noreturn;

comptime {
    switch (builtin.os.tag) {
        .linux => @export(&_start_linux, .{ .name = "_start" }),
        else => @compileError("Unsupported OS"),
    }
}

/// Linux entrypoint. Initializes the stack, then jumps to the runtime initialization routine
fn _start_linux() callconv(.naked) noreturn {
    switch (builtin.cpu.arch) {
        .x86_64 => asm volatile (
            \\ xor %%ebp, %%ebp
            \\ mov %%rsp, %%rdi
            \\ andq $-16, %%rsp
            \\ callq %[entry:P]
            :
            : [entry] "X" (&__rt_entry_linux),
        ),
        else => @compileError("Unsupported arch"),
    }
}
