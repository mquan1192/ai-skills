const std = @import("std");
const Io = std.Io;

pub fn writeStock(io: Io, file: Io.File, count: u32) !void {
    var buffer: [64]u8 = undefined;
    const file_writer = file.writer(io, &buffer);
    var out = file_writer.interface; // flagged
    try out.print("stock {d}\n", .{count});
    try out.flush();
}

pub fn firstTicket(io: Io, file: Io.File) !u8 {
    var buffer: [64]u8 = undefined;
    var in: Io.Reader = file.reader(io, &buffer).interface; // flagged
    return in.takeByte();
}
