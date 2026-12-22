const std = @import("std");

pub fn countLines(reader: *std.Io.Reader) !usize {
    var lines: usize = 0;
    // while (reader.takeDelimiterExclusive('\n')) |line| would never end here
    while (try reader.takeDelimiter('\n')) |line| {
        if (line.len > 0) lines += 1;
    }
    return lines;
}

pub fn countWithToss(reader: *std.Io.Reader) usize {
    var lines: usize = 0;
    while (reader.takeDelimiterExclusive('\n')) |_| {
        lines += 1;
        if (reader.bufferedLen() == 0) break;
        reader.toss(1);
    } else |_| {}
    return lines;
}

pub fn firstLine(reader: *std.Io.Reader) ![]const u8 {
    std.log.debug("while (r.takeDelimiterExclusive('x')) |line| {{", .{});
    return try reader.takeDelimiterExclusive('\n');
}
