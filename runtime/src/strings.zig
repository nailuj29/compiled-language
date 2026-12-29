const gc = @import("./gc.zig");
const allocator = &@import("./initrt.zig").allocator;
const std = @import("std");

/// A fat pointer to an array of bytes. Not 0-terminated
/// TODO: include a vtable here
pub const String = extern struct {
    len: u64,
    ptr: [*]const u8,
};

const TRUE = String{
    .len = 4,
    .ptr = "true",
};

const FALSE = String{
    .len = 5,
    .ptr = "false",
};

/// Concatenates two strings, allocating a new string to the heap
pub fn stringConcat(a: *String, b: *String) callconv(.c) *String {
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
pub fn stringEqual(a: *String, b: *String) callconv(.c) bool {
    if (a.len != b.len) return false;

    for (a.ptr[0..a.len], 0..) |c, i| {
        if (c != b.ptr[i]) return false;
    }

    return true;
}

pub fn intToString(num: i64) callconv(.c) *String {
    var buf: [20]u8 = undefined;
    const str = std.mem.print(&buf, "{d}", .{num}) catch @panic("Cannot format number");
    const rtStr = gc.alloc(String);
    const strBuf = gc.allocMany(u8, str.len);
    @memcpy(strBuf, str);
    rtStr.ptr = strBuf;
    rtStr.len = str.len;
    return rtStr;
}

pub fn floatToString(num: f64) callconv(.c) *String {
    var buf: [20]u8 = undefined;
    const str = std.mem.print(&buf, "{d}", .{num}) catch @panic("Cannot format number");
    const rtStr = gc.alloc(String);
    const strBuf = gc.allocMany(u8, str.len);
    @memcpy(strBuf, str);
    rtStr.ptr = strBuf;
    rtStr.len = str.len;
    return rtStr;
}

pub fn boolToString(b: bool) callconv(.c) *const String {
    if (b) {
        return &TRUE;
    } else {
        return &FALSE;
    }
}

comptime {
    @export(&stringConcat, .{ .name = "$$3bif12stringConcat2sss" });
    @export(&stringEqual, .{ .name = "$$3bif8stringEq2ssb" });
    @export(&intToString, .{ .name = "$$3bif8toString1is" });
    @export(&floatToString, .{ .name = "$$3bif8toString1fs" });
    @export(&boolToString, .{ .name = "$$3bif8toString1bs" });
}
