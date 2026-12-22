const std = @import("std");

pub fn countLines(reader: *std.Io.Reader) usize {
    var lines: usize = 0;
    while (reader.takeDelimiterExclusive('\n')) |line| { // flagged
        if (line.len > 0) lines += 1;
    } else |_| {}
    return lines;
}

pub fn sumStock(file_reader: *std.Io.File.Reader) !u64 {
    var sum: u64 = 0;
    while (file_reader.interface.takeDelimiterExclusive('\n') catch null) |line| { // flagged
        sum += try std.fmt.parseInt(u64, line, 10);
    }
    return sum;
}
