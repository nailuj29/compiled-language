const allocator = &@import("./initrt.zig").allocator;
const std = @import("std");
const builtin = @import("builtin");

/// A header for a GC allocation
const GCAllocation = struct {
    marked: bool,
    size: usize,
    alignment: std.mem.Alignment,
    data_addr: ?*anyopaque,
    next: ?*GCAllocation,
};

/// The root of the GC. Contains no data.
var gc_root: GCAllocation = .{
    .marked = false,
    .data_addr = null,
    .size = 0,
    .alignment = .@"1",
    .next = null,
};

/// The amount of memory the GC has allocated
var allocated_memory: usize = 0;

/// The current threshold before the GC will run
var gc_max: usize = 1024 * 1024;

/// The factor to increase gc_max by after running the GC
const GC_FACTOR = 2;

/// Allocates a single item using the GC
pub fn alloc(comptime T: type) *T {
    if (builtin.mode == .debug) {
        std.debug.print("GC DEBUG: Allocating a {}\n", .{T});
    }

    var header = allocator.create(GCAllocation) catch @panic("OOM");
    header.marked = false;
    header.next = gc_root.next;
    gc_root.next = header;

    const data = allocator.create(T) catch @panic("OOM");
    header.size = @sizeOf(T);
    header.alignment = .of(T);
    header.data_addr = data;

    allocated_memory += header.size;

    return data;
}

/// Allocates many items with an optional explicit alignment using the GC
pub fn allocManyAligned(
    comptime T: type,
    comptime alignment: ?std.mem.Alignment,
    size: usize,
) [*]align(if (alignment) |a| a.toByteUnits() else @alignOf(T)) T {
    if (builtin.mode == .debug) {
        std.debug.print("GC DEBUG: Allocating {} {}s\n", .{ size, T });
    }
    var header = allocator.create(GCAllocation) catch @panic("OOM");
    header.marked = false;
    header.next = gc_root.next;
    gc_root.next = header;

    const data = allocator.alignedAlloc(T, alignment, size) catch @panic("OOM");
    header.size = @sizeOf(T) * size;
    header.alignment = alignment orelse .of(T);
    header.data_addr = data.ptr;

    allocated_memory += header.size;

    return data.ptr;
}

/// Allocates many items using the GC
pub fn allocMany(comptime T: type, size: usize) [*]T {
    return allocManyAligned(T, null, size);
}

pub export fn allocRaw(size: usize) callconv(.c) *anyopaque {
    return allocManyAligned(u8, .@"8", size);
}

comptime {
    @export(&allocRaw, .{ .name = "__new" });
}
