const std = @import("std");

extern fn __entry() callconv(.c) void;

pub export fn __rt_entry_linux(sp: [*]usize) callconv(.c) noreturn {
    const argc = sp[0];
    const argv: [*][*:0]u8 = @ptrCast(sp + 1);
    _ = .{ argc, argv };

    // TODO: Init GC, etc

    __entry();
    std.os.linux.exit_group(0);
}
