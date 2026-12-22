const std = @import("std");
const Allocator = std.mem.Allocator;

pub const Report = struct {
    arena: std.heap.ArenaAllocator,

    pub fn init(gpa: Allocator) Report {
        // not: return .{ .arena = arena, .allocator = arena.allocator() };
        return .{ .arena = .init(gpa) };
    }
    pub fn allocator(report: *Report) Allocator {
        return report.arena.allocator();
    }
};

pub fn total(gpa: Allocator, prices: []const u64) !u64 {
    var arena: std.heap.ArenaAllocator = .init(gpa);
    defer arena.deinit();
    const copy = try arena.allocator().dupe(u64, prices);
    var sum: u64 = 0;
    for (copy) |price| sum += price;
    std.log.debug("return .{{ .a = arena.allocator() }}", .{});
    return sum;
}

const Task = struct { alloc: Allocator, count: usize };

fn runTask(task: Task) !usize {
    return (try task.alloc.alloc(u64, task.count)).len;
}

pub fn runInArena(gpa: Allocator, count: usize) !usize {
    var arena: std.heap.ArenaAllocator = .init(gpa);
    defer arena.deinit();
    return runTask(.{ .alloc = arena.allocator(), .count = count });
}
