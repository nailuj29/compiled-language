const allocator = &@import("./initrt.zig").allocator;

/// A header for a GC allocation
const GCAllocation = struct {
    marked: bool,
    size: usize,
    data_addr: ?*anyopaque,
    next: ?*GCAllocation,
};

/// The root of the GC. Contains no data.
var gc_root: GCAllocation = .{
    .marked = false,
    .data_addr = null,
    .size = 0,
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
    var header = allocator.create(GCAllocation) catch @panic("OOM");
    if (gc_root.next) |next| {
        header.next = next;
    }
    gc_root.next = header;

    const data = allocator.create(T) catch @panic("OOM");
    header.size = @sizeOf(T);
    header.data_addr = data;

    allocated_memory += header.size;

    return data;
}

/// Allocates many items using the GC
pub fn allocMany(comptime T: type, size: usize) [*]T {
    var header = allocator.create(GCAllocation) catch @panic("OOM");
    if (gc_root.next == null) {
        gc_root.next = header;
    } else {
        header.next = gc_root.next;
        gc_root.next = header;
    }

    const data = allocator.alloc(T, size) catch @panic("OOM");
    header.size = @sizeOf(T) * size;
    header.data_addr = data.ptr;

    allocated_memory += header.size;

    return data.ptr;
}

pub export fn allocRaw(size: usize) callconv(.c) *anyopaque {
    return allocMany(u8, size);
}

comptime {
    @export(&allocRaw, .{ .name = "__new" });
}
