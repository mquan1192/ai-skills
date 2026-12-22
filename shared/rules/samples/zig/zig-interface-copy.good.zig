const std = @import("std");
const Io = std.Io;

pub fn writeStock(io: Io, file: Io.File, count: u32) !void {
    var buffer: [64]u8 = undefined;
    var file_writer = file.writer(io, &buffer);
    // var out = file_writer.interface; would be a copy
    const out: *Io.Writer = &file_writer.interface;
    try out.print("var out = file_writer.interface; {d}\n", .{count});
    try out.flush();
}

pub fn firstTicket(io: Io, file: Io.File) !u8 {
    var buffer: [64]u8 = undefined;
    var file_reader = file.reader(io, &buffer);
    const waiting = file_reader.interface.bufferedLen();
    if (waiting > 0) return error.NotEmpty;
    return file_reader.interface.takeByte();
}

const Device = struct { interface: u8 };

pub fn deviceInterface(device: Device) u8 {
    const number = device.interface;
    return number;
}
