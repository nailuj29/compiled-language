const initrt = @import("./initrt.zig");
const allocator = &initrt.allocator;
const std = @import("std");
const builtin = @import("builtin");

/// The alignment of all GC allocations
const GC_ALIGN: std.mem.Alignment = .@"16";

/// A header for a GC allocation
const GCAllocation = struct {
    marked: bool,
    data: []align(GC_ALIGN.toByteUnits()) u8,
    next: ?*GCAllocation,
};

/// An empty buffer for the root
var empty_buf: [0]u8 align(GC_ALIGN.toByteUnits()) = .{};

/// The root of the GC. Contains no data.
var gc_root: GCAllocation = .{
    .marked = false,
    .data = &empty_buf,
    .next = null,
};

/// The amount of memory the GC has allocated
var allocated_memory: usize = 0;

/// The current threshold before the GC will run
var gc_max: usize = 1024 * 1024;

/// The factor to increase gc_max by after running the GC
const GC_FACTOR = 2;

/// The base of the stack, set at initialization
var stack_base: usize = undefined;

/// Whether or not to print the debug messages when in a debug build
const GC_DEBUG = false;

/// Initializes the GC with the proper stack base
pub fn init(stk_base: usize) void {
    stack_base = stk_base;
}

/// Allocates a certain number of bytes using the GC
fn allocBytes(size: usize) []align(GC_ALIGN.toByteUnits()) u8 {
    if (allocated_memory > gc_max) {
        collect();
    }

    if (allocated_memory > gc_max) {
        gc_max *= GC_FACTOR;
    }

    var header = allocator.create(GCAllocation) catch @panic("OOM");
    header.marked = false;
    header.next = gc_root.next;
    gc_root.next = header;

    const data = allocator.alignedAlloc(u8, GC_ALIGN, size) catch @panic("OOM");
    header.data = data;

    allocated_memory += data.len;
    allocated_memory += @sizeOf(GCAllocation);

    return data;
}

/// Allocates a single item using the GC
pub fn alloc(comptime T: type) *T {
    comptime std.debug.assert(@alignOf(T) <= GC_ALIGN.toByteUnits());
    if (comptime builtin.mode == .debug and GC_DEBUG) {
        std.debug.print("GC DEBUG: Allocating a {}\n", .{T});
    }

    const data = allocBytes(@sizeOf(T));
    return @ptrCast(data.ptr);
}

/// Allocates many items with an optional explicit alignment using the GC
pub fn allocManyAligned(
    comptime T: type,
    comptime alignment: ?std.mem.Alignment,
    size: usize,
) [*]align(if (alignment) |a| a.toByteUnits() else @alignOf(T)) T {
    comptime {
        const req_align = if (alignment) |a| a.toByteUnits() else @alignOf(T);
        std.debug.assert(req_align <= GC_ALIGN.toByteUnits());
    }
    if (comptime builtin.mode == .debug and GC_DEBUG) {
        std.debug.print("GC DEBUG: Allocating {} {}s\n", .{ size, T });
    }

    const data = allocBytes(@sizeOf(T) * size);
    return @ptrCast(data.ptr);
}

/// Allocates many items using the GC
pub fn allocMany(comptime T: type, size: usize) [*]T {
    return allocManyAligned(T, null, size);
}

/// Allocates a number of bytes, returning a raw pointer to the allocated bytes
pub export fn allocRaw(size: usize) callconv(.c) *anyopaque {
    return allocManyAligned(u8, .@"8", size);
}

/// Runs one cycle of the garbage collector
pub fn collect() void {
    var a: u8 = undefined;
    const stack_top = @intFromPtr(&a);
    if (comptime builtin.mode == .debug and GC_DEBUG) {
        std.debug.print("GC DEBUG: Stack bounds: 0x{x}..0x{x}\n", .{ stack_top, stack_base });
    }

    visitMemRange(stack_top, stack_base);

    sweep();
}

/// Visits all potential pointers between start and end
fn visitMemRange(start: usize, end: usize) void {
    var current = std.mem.alignForward(usize, start, @alignOf(usize));
    if (comptime builtin.mode == .debug and GC_DEBUG) {
        std.debug.print("GC DEBUG: Visiting memory range 0x{x}..0x{x}\n", .{ start, end });
    }
    while (current < end) {
        const val = @as(*const usize, @ptrFromInt(current)).*;
        visit(val);
        current += 8;
    }
}

/// Sweeps any non-marked allocations
fn sweep() void {
    var prev: *GCAllocation = &gc_root;
    while (prev.next) |node| {
        if (!node.marked) {
            if (comptime builtin.mode == .debug and GC_DEBUG) {
                std.debug.print("GC DEBUG: Freeing allocation address {*}\n", .{node.data.ptr});
            }
            const next = node.next;
            allocated_memory -= node.data.len;
            allocated_memory -= @sizeOf(GCAllocation);
            allocator.free(node.data);
            allocator.destroy(node);
            prev.next = next;
        } else {
            node.marked = false;
            prev = node;
        }
    }
}

/// Finds an allocation header given a possible address
fn findAllocation(addr: usize) ?*GCAllocation {
    var current = gc_root.next;
    while (current) |node| : (current = node.next) {
        const start = @intFromPtr(node.data.ptr);
        const end = start + node.data.len;
        if (addr >= start and addr < end) {
            return node;
        }
    }
    return null;
}

/// Visits a single address
fn visit(addr: usize) void {
    if (comptime builtin.mode == .debug and GC_DEBUG) {
        std.debug.print("GC DEBUG: Visting address 0x{x}\n", .{addr});
    }
    const allocation = findAllocation(addr);
    if (allocation) |header| {
        if (comptime builtin.mode == .debug and GC_DEBUG) {
            std.debug.print("GC DEBUG: Marking allocation for address 0x{x}\n", .{addr});
        }
        header.marked = true;

        const allocAddr = @intFromPtr(header.data.ptr);

        visitMemRange(allocAddr, allocAddr + header.data.len);
    }
}

comptime {
    @export(&allocRaw, .{ .name = "__new" });
}
