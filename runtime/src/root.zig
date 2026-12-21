const std = @import("std");

pub const panic = std.debug.no_panic;

pub const io = @import("io.zig");

comptime {
    _ = io.print;
}
