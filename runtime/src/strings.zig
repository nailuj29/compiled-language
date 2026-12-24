const gc = @import("./gc.zig");
const allocator = &@import("./initrt.zig").allocator;

pub const String = extern struct {
    len: u64,
    ptr: [*]const u8,
};

pub export fn stringConcat(a: *String, b: *String) *String {
    const newString = gc.alloc(String);
    const newLen = a.len + b.len;
    newString.len = newLen;
    const newBuf = gc.allocMany(u8, newLen);
    newString.ptr = newBuf;
    @memcpy(newBuf[0..a.len], a.ptr);
    @memcpy(newBuf[a.len..newLen], b.ptr);

    return newString;
}

comptime {
    @export(&stringConcat, .{ .name = "__op_string__plus" });
}
