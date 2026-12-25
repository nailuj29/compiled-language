const std = @import("std");
const builtin = @import("builtin");

/// Disables panicking on a release build to shrink the binary
pub const panic = if (builtin.mode == .debug)
    std.debug.FullPanic(std.debug.defaultPanic)
else
    std.debug.no_panic;

/// Disables error and stack traces on a release build to shrink the binary
pub const std_options: std.Options = .{
    .unexpected_error_tracing = builtin.mode == .debug,
    .allow_stack_tracing = builtin.mode == .debug,
};

pub const io = @import("io.zig");
pub const initrt = @import("initrt.zig");
pub const gc = @import("gc.zig");
pub const strings = @import("strings.zig");

comptime {
    _ = io;
    _ = initrt;
    _ = gc;
    _ = strings;
    if (builtin.is_test) {
        @export(&struct {
            fn entry() callconv(.c) void {}
        }.entry, .{ .name = "__entry" });
    }
}
