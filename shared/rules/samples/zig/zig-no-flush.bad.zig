const std = @import("std");
const Io = std.Io;

pub fn saveTotal(io: Io, dir: Io.Dir, total: u64) !void {
    const file = try dir.createFile(io, "total.txt", .{});
    defer file.close(io);
    var buffer: [256]u8 = undefined;
    var writer = file.writer(io, &buffer);
    try writer.interface.print("total {d}\n", .{total}); // flagged
}

pub fn listOrders(io: Io, ids: []const u32) !void {
    var buffer: [256]u8 = undefined;
    var stdout: Io.File.Writer = .init(.stdout(), io, &buffer);
    for (ids) |id| {
        try stdout.interface.print("order {d}\n", .{id}); // flagged
    }
}
