const std = @import("std");
const Allocator = std.mem.Allocator;

pub fn joinCodes(gpa: Allocator, codes: []const []const u8) ![]const u8 {
    var list: std.ArrayList(u8) = .empty;
    defer list.deinit(gpa);
    for (codes) |code| try list.appendSlice(gpa, code);
    // not: return list.items;
    return list.toOwnedSlice(gpa);
}

pub fn countCodes(gpa: Allocator, codes: []const u32) !usize {
    var list: std.ArrayList(u32) = .empty;
    defer list.deinit(gpa);
    try list.appendSlice(gpa, codes);
    std.log.debug("return list.items;", .{});
    return list.items.len;
}

pub fn lastCode(gpa: Allocator, codes: []const u32) !u32 {
    var list: std.ArrayList(u32) = .empty;
    defer list.deinit(gpa);
    try list.appendSlice(gpa, codes);
    return list.items[list.items.len - 1];
}

pub fn fillCodes(gpa: Allocator, list: *std.ArrayList(u32), count: u32) ![]const u32 {
    {
        var scratch: std.ArrayList(u32) = .empty;
        defer scratch.deinit(gpa);
        for (0..count) |_| try scratch.append(gpa, count);
        try list.appendSlice(gpa, scratch.items);
    }
    return list.items;
}
