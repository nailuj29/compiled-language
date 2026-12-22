const std = @import("std");

pub const panic = std.debug.no_panic;

pub const io = @import("io.zig");
pub const initrt = @import("initrt.zig");

comptime {
    _ = io.print;
    _ = initrt.__rt_entry_linux;
}
