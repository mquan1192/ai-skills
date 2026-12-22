const std = @import("std");
const Allocator = std.mem.Allocator;

pub const Report = struct {
    arena: std.heap.ArenaAllocator,
    allocator: Allocator,

    pub fn init(gpa: Allocator) Report {
        var arena = std.heap.ArenaAllocator.init(gpa);
        return .{ .arena = arena, .allocator = arena.allocator() }; // flagged
    }
};

pub const Invoice = struct {
    memory: std.heap.ArenaAllocator,
    alloc: Allocator,
};

pub fn openInvoice(gpa: Allocator) Invoice {
    var memory: std.heap.ArenaAllocator = .init(gpa);
    return Invoice{
        .memory = memory,
        .alloc = memory.allocator(), // flagged
    };
}
