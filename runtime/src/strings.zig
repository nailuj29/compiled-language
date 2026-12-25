const gc = @import("./gc.zig");
const allocator = &@import("./initrt.zig").allocator;

/// A fat pointer to an array of bytes. Not 0-terminated
/// TODO: include a vtable here
pub const String = extern struct {
    len: u64,
    ptr: [*]const u8,
};

/// Concatenates two strings, allocating a new string to the heap
pub export fn stringConcat(a: *String, b: *String) callconv(.c) *String {
    const newString = gc.alloc(String);
    const newLen = a.len + b.len;
    newString.len = newLen;
    const newBuf = gc.allocMany(u8, newLen);
    newString.ptr = newBuf;
    @memcpy(newBuf[0..a.len], a.ptr);
    @memcpy(newBuf[a.len..newLen], b.ptr);

    return newString;
}

/// Checks if two strings are equal
pub export fn stringEqual(a: *String, b: *String) callconv(.c) bool {
    if (a.len != b.len) return false;

    for (a.ptr[0..a.len], 0..) |c, i| {
        if (c != b.ptr[i]) return false;
    }

    return true;
}

comptime {
    @export(&stringConcat, .{ .name = "__op_string__plus" });
    @export(&stringEqual, .{ .name = "__op_string__eq" });
}
