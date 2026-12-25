const std = @import("std");
const builtin = @import("builtin");
const gc = @import("./gc.zig");
const elf = std.elf;
const linux = std.os.linux;

/// The user-defined entry point.
/// TODO: this should be in a manifest struct with other runtime-relevant info
extern fn __entry() callconv(.c) void;

var gpa: std.heap.SafeAllocator = .init(
    std.heap.page_allocator,
    if (builtin.mode == .debug) .{} else .{ .stack_trace_frames = 0 },
);
/// The allocator; initialized here and exposed to the GC
pub var allocator: std.mem.Allocator = undefined;

/// Gets a value from auxv
fn getauxvalImpl(index: usize) callconv(.c) usize {
    const auxv = linux.elf_aux_maybe orelse return 0;
    var i: usize = 0;
    while (auxv[i].a_type != elf.AT.NULL) : (i += 1) {
        if (auxv[i].a_type == index) return auxv[i].a_un.a_val;
    }
    return 0;
}

comptime {
    @export(&getauxvalImpl, .{ .name = "getauxval", .linkage = .weak });
}

/// Initializes the runtime on a linux build
pub export fn __rt_entry_linux(sp: [*]usize) callconv(.c) noreturn {
    const argc = sp[0];
    const argv: [*][*:0]u8 = @ptrCast(sp + 1);

    // Skip argv + its NULL terminator, then scan envp + its NULL terminator to reach auxv.
    const envp: [*:null]?[*:0]u8 = @ptrCast(@alignCast(argv + argc + 1));
    var envp_len: usize = 0;
    while (envp[envp_len] != null) : (envp_len += 1) {}

    linux.elf_aux_maybe = @ptrCast(@alignCast(envp + envp_len + 1));

    allocator = gpa.allocator();
    var a: u8 = undefined;
    // TODO: Init GC, etc
    gc.init(@intFromPtr(&a));

    __entry();

    gc.collect();

    _ = gpa.deinit();

    linux.exit_group(0);
}
