const std = @import("std");
const Io = std.Io;
const Allocator = std.mem.Allocator;

// ZIG-CORE-01
pub fn lineAmount(price: u32, quantity: u32) u64 {
    return @as(u64, price) * quantity;
}

// ZIG-CORE-02
pub fn shortName(name: []const u8) []const u8 {
    if (name.len <= 10) return name;
    var end: usize = 10;
    while (end > 0 and name[end] & 0xC0 == 0x80) end -= 1;
    return name[0..end];
}

// ZIG-CORE-03
pub fn orderDay(unix_seconds: u64) u47 {
    const utc_plus_9 = 9 * std.time.s_per_hour;
    const at: std.time.epoch.EpochSeconds = .{ .secs = unix_seconds + utc_plus_9 };
    return at.getEpochDay().day;
}

// ZIG-CORE-04
const tax = struct {
    fn withTax(amount: u64) u64 {
        return amount * 110 / 100;
    }
    test "tax is added" {
        try std.testing.expectEqual(110, withTax(100));
    }
};
test {
    _ = tax; // the same line is needed for a file: _ = @import("tax.zig");
}

// ZIG-CORE-05
pub fn saveTotal(io: Io, dir: Io.Dir, total: u64) !void {
    const file = try dir.createFile(io, "total.txt", .{});
    defer file.close(io);
    var buffer: [256]u8 = undefined;
    var writer = file.writer(io, &buffer);
    try writer.interface.print("total {d}\n", .{total});
    try writer.interface.flush();
}

// ZIG-CORE-06
fn logLine(writer: *Io.Writer, text: []const u8) !void {
    try writer.print("{s}\n", .{text});
    try writer.flush();
}
pub fn logOrder(io: Io, file: Io.File) !void {
    var buffer: [64]u8 = undefined;
    var writer = file.writer(io, &buffer);
    try logLine(&writer.interface, "order opened");
    try logLine(&writer.interface, "order paid");
}

// ZIG-CORE-07
pub fn writeStock(io: Io, file: Io.File, count: u32) !void {
    var buffer: [64]u8 = undefined;
    var file_writer = file.writer(io, &buffer);
    const out = &file_writer.interface;
    try out.print("stock {d}\n", .{count});
    try out.flush();
}

// ZIG-CORE-08
pub fn countLines(reader: *Io.Reader) !usize {
    var lines: usize = 0;
    while (try reader.takeDelimiter('\n')) |line| {
        if (line.len > 0) lines += 1;
    }
    return lines;
}

// ZIG-CORE-09
fn sendTickets(io: Io, queue: *Io.Queue(u32)) void {
    for (1..5) |id| queue.putOne(io, @intCast(id)) catch return;
}
pub fn sumTickets(io: Io) !u32 {
    var slots: [1]u32 = undefined;
    var queue: Io.Queue(u32) = .init(&slots);
    var sender = try io.concurrent(sendTickets, .{ io, &queue });
    defer sender.cancel(io);
    var sum: u32 = 0;
    for (1..5) |_| sum += try queue.getOne(io);
    return sum;
}

// ZIG-CORE-10
fn loadPrice(id: u32) !u64 {
    return if (id == 0) error.NotFound else id * 10;
}
pub fn addPrices(io: Io, first: u32, second: u32) !u64 {
    var a = io.async(loadPrice, .{first});
    defer _ = a.cancel(io) catch {};
    var b = io.async(loadPrice, .{second});
    defer _ = b.cancel(io) catch {};
    return try a.await(io) + try b.await(io);
}

// ZIG-CORE-11
pub fn pollStock(io: Io, polls: *std.atomic.Value(u32)) void {
    while (true) {
        _ = polls.fetchAdd(1, .monotonic);
        io.sleep(.fromMilliseconds(5), .awake) catch |err| switch (err) {
            error.Canceled => return,
        };
    }
}

// ZIG-MEM-01
pub fn invoiceLines(gpa: Allocator, count: usize) ![]const u8 {
    var list: std.ArrayList(u8) = .empty;
    errdefer list.deinit(gpa);
    for (0..count) |_| try list.appendSlice(gpa, "line\n");
    return list.toOwnedSlice(gpa);
}

// ZIG-MEM-02
pub const Report = struct {
    arena: std.heap.ArenaAllocator,
    pub fn init(gpa: Allocator) Report {
        return .{ .arena = .init(gpa) };
    }
    pub fn allocator(report: *Report) Allocator {
        return report.arena.allocator();
    }
};

// ZIG-MEM-03
pub fn repeatFirst(gpa: Allocator, stock: *std.ArrayList(u64), times: usize) !u64 {
    for (0..times) |_| try stock.append(gpa, 0);
    const first = &stock.items[0];
    first.* += times;
    return stock.items[0];
}

// ZIG-MEM-04
pub fn countItems(arena: Allocator, reader: *Io.Reader) !std.StringHashMapUnmanaged(u32) {
    var counts: std.StringHashMapUnmanaged(u32) = .empty;
    while (try reader.takeDelimiter('\n')) |item| {
        const entry = try counts.getOrPut(arena, item);
        if (!entry.found_existing) {
            entry.key_ptr.* = try arena.dupe(u8, item);
            entry.value_ptr.* = 0;
        }
        entry.value_ptr.* += 1;
    }
    return counts;
}

// ZIG-MEM-05
pub const Order = struct { code: []u8, note: []u8 };
pub fn makeOrder(gpa: Allocator, code: []const u8, note: []const u8) !Order {
    const own_code = try gpa.dupe(u8, code);
    errdefer gpa.free(own_code);
    const own_note = try gpa.dupe(u8, note);
    return .{ .code = own_code, .note = own_note };
}
