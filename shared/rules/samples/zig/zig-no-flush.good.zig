const std = @import("std");
const Io = std.Io;

pub fn saveTotal(io: Io, file: Io.File, total: u64) !void {
    var buffer: [256]u8 = undefined;
    var writer = file.writer(io, &buffer);
    try writer.interface.print("total {d}\n", .{total});
    try writer.interface.flush();
}

pub fn listOrders(io: Io, file: Io.File, ids: []const u32) !void {
    var buffer: [256]u8 = undefined;
    var writer = file.writer(io, &buffer);
    const out = &writer.interface;
    try writer.interface.writeAll("orders\n");
    try writeIds(out, ids);
}

fn writeIds(out: *Io.Writer, ids: []const u32) !void {
    for (ids) |id| try out.print("{d}\n", .{id});
    try out.flush();
}

pub fn saveLast(io: Io, file: Io.File) !void {
    var buffer: [256]u8 = undefined;
    var writer = file.writer(io, &buffer);
    // var other = file.writer(io, &buffer); other.interface.print(...)
    try writer.interface.writeAll("var w = file.writer(io, &b); w.interface.print();");
    try writer.end();
}
