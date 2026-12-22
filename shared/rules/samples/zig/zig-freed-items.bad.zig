const std = @import("std");
const Allocator = std.mem.Allocator;

pub fn joinCodes(gpa: Allocator, codes: []const []const u8) ![]const u8 {
    var list: std.ArrayList(u8) = .empty;
    defer list.deinit(gpa);
    for (codes) |code| {
        try list.appendSlice(gpa, code);
    }
    return list.items; // flagged
}

pub fn openTickets(gpa: Allocator, ids: []const u32) ![]u32 {
    var found: std.ArrayList(u32) = .empty;
    defer found.deinit(gpa);
    for (ids) |id| {
        if (id == 0) return found.items; // flagged
        try found.append(gpa, id);
    }
    return error.NoEnd;
}
