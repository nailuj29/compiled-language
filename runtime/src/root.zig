const std = @import("std");

pub const panic = std.debug.no_panic;

pub const std_options: std.Options = .{
    .unexpected_error_tracing = false,
};

pub const io = @import("io.zig");
pub const initrt = @import("initrt.zig");
pub const strings = @import("strings.zig");

comptime {
    _ = io;
    _ = initrt;
    _ = strings;
}
