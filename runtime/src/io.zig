const std = @import("std");
const linux = std.os.linux;

pub const String = extern struct {
    len: u64,
    ptr: [*]const u8,
};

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

pub fn print(str: *const String) callconv(.c) void {
    writeAll(linux.STDOUT_FILENO, str.ptr[0..str.len]);
    writeAll(linux.STDOUT_FILENO, "\n");
}

comptime {
    @export(&print, .{ .name = "__bif_print" });
}
