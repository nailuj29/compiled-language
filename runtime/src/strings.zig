const allocator = &@import("./initrt.zig").allocator;

pub const String = extern struct {
    len: u64,
    ptr: [*]const u8,
};

pub export fn stringConcat(a: *String, b: *String) *String {
    // TODO: This leaks the strings for now. Make it not do that :)
    const newString = allocator.*.create(String) catch @panic("OOM");
    const newLen = a.len + b.len;
    newString.len = newLen;
    const newBuf = allocator.*.alloc(u8, newLen) catch @panic("OOM");
    newString.ptr = newBuf.ptr;
    @memcpy(newBuf[0..a.len], a.ptr);
    @memcpy(newBuf[a.len..newLen], b.ptr);

    return newString;
}

comptime {
    @export(&stringConcat, .{ .name = "__op_string__plus" });
}
