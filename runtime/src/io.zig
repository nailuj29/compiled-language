const std = @import("std");
const linux = std.os.linux;

const String = @import("./strings.zig").String;

/// Writes a slice of bytes to the linux file descriptor
fn writeAll(fd: linux.fd_t, bytes: []const u8) void {
    var offset: usize = 0;
    while (offset < bytes.len) {
        const rc = linux.write(fd, bytes.ptr + offset, bytes.len - offset);
        switch (linux.errno(rc)) {
            .SUCCESS => offset += rc,
            .INTR => continue,
            else => return,
        }
    }
}

/// Prints a String to stdout followed by a newline
pub fn println(str: *const String) callconv(.c) void {
    writeAll(linux.STDOUT_FILENO, str.ptr[0..str.len]);
    writeAll(linux.STDOUT_FILENO, "\n");
}

/// Prints a String to stdout
pub fn print(str: *const String) callconv(.c) void {
    writeAll(linux.STDOUT_FILENO, str.ptr[0..str.len]);
}

/// Prints an integer to stdout
pub fn printInt(num: i64) callconv(.c) void {
    var buf: [20]u8 = undefined;
    const str = std.mem.print(&buf, "{d}", .{num}) catch @panic("Cannot format number");
    writeAll(linux.STDOUT_FILENO, str);
}

/// Prints an integer to stdout followed by a newline
pub fn printlnInt(num: i64) callconv(.c) void {
    printInt(num);
    writeAll(linux.STDOUT_FILENO, "\n");
}

/// Prints a boolean to stdout
pub fn printBool(b: bool) callconv(.c) void {
    if (b) {
        writeAll(linux.STDOUT_FILENO, "true");
    } else {
        writeAll(linux.STDOUT_FILENO, "false");
    }
}

/// Prints an integer to stdout followed by a newline
pub fn printlnBool(b: bool) callconv(.c) void {
    printBool(b);
    writeAll(linux.STDOUT_FILENO, "\n");
}

/// Prints a floating point number to stdout
pub fn printFloat(num: f64) callconv(.c) void {
    var buf: [20]u8 = undefined;
    const str = std.mem.print(&buf, "{d}", .{num}) catch @panic("Cannot format number");
    writeAll(linux.STDOUT_FILENO, str);
}

/// Prints a floating point number to stdout followed by a newline
pub fn printlnFloat(num: f64) callconv(.c) void {
    printFloat(num);
    writeAll(linux.STDOUT_FILENO, "\n");
}

comptime {
    @export(&println, .{ .name = "$$3bif7println1sv" });
    @export(&printlnInt, .{ .name = "$$3bif7println1iv" });
    @export(&printlnFloat, .{ .name = "$$3bif7println1fv" });
    @export(&printlnBool, .{ .name = "$$3bif7println1bv" });
    @export(&print, .{ .name = "$$3bif5print1sv" });
    @export(&printInt, .{ .name = "$$3bif5print1iv" });
    @export(&printFloat, .{ .name = "$$3bif5print1fv" });
    @export(&printBool, .{ .name = "$$3bif5print1bv" });
}
