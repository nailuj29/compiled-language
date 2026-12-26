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

/// Prints an integer to stdout
pub fn printFloat(num: f64) callconv(.c) void {
    var buf: [20]u8 = undefined;
    const str = std.mem.print(&buf, "{d}", .{num}) catch @panic("Cannot format number");
    writeAll(linux.STDOUT_FILENO, str);
}

comptime {
    @export(&println, .{ .name = "__bif_println" });
    @export(&print, .{ .name = "__bif_print" });
    @export(&printInt, .{ .name = "__bif_printInt" });
    @export(&printFloat, .{ .name = "__bif_printFloat" });
}
