const std = @import("std");
const String = @import("./strings.zig").String;

fn typeCode(comptime T: type) []const u8 {
    return switch (T) {
        bool => "b",
        f64 => "f",
        i64 => "i",
        *String, *const String => "s",
        void => "v",
        else => @compileError("Unsupported BIF type: " ++ @typeName(T)),
    };
}

/// Mangles a function signature into the compiler's symbol naming format
pub fn mangle(
    comptime mod_name: []const u8,
    comptime name: []const u8,
    comptime Fn: type,
) []const u8 {
    const info = @typeInfo(Fn).@"fn";
    comptime var out: []const u8 = std.fmt.comptimePrint(
        "$${d}{s}{d}{s}{d}",
        .{ mod_name.len, mod_name, name.len, name, info.param_types.len },
    );

    inline for (info.param_types) |param_type| {
        out = out ++ typeCode(param_type.?);
    }

    out = out ++ typeCode(info.return_type.?);
    return out;
}

/// Exports a BIF function using its mangled `bif` symbol name
pub fn exportBif(comptime name: []const u8, comptime func_ptr: anytype) void {
    const Fn = @typeInfo(@TypeOf(func_ptr)).pointer.child;
    const info = @typeInfo(Fn).@"fn";
    if (!info.attrs.@"callconv".eql(.c)) {
        @compileError("BIF '" ++ name ++ "' must use callconv(.c)");
    }
    @export(func_ptr, .{ .name = mangle("bif", name, Fn) });
}
