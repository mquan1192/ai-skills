const std = @import("std");
const Io = std.Io;
const Allocator = std.mem.Allocator;

// ZIG-CORE-01
pub fn lineAmount(price: u32, quantity: u32) u64 {
    return price * quantity;
}

// ZIG-CORE-02
pub fn shortName(name: []const u8) []const u8 {
    return name[0..@min(name.len, 10)];
}

// ZIG-CORE-03
pub fn orderDay(unix_seconds: u64) u47 {
    const at: std.time.epoch.EpochSeconds = .{ .secs = unix_seconds };
    return at.getEpochDay().day;
}

// ZIG-CORE-04
const tax = struct {
    fn withTax(amount: u64) u64 {
        return amount * 11 / 100;
    }
    test "tax is added" {
        try std.testing.expectEqual(110, withTax(100));
    }
};

// ZIG-CORE-05
pub fn saveTotal(io: Io, dir: Io.Dir, total: u64) !void {
    const file = try dir.createFile(io, "total.txt", .{});
    defer file.close(io);
    var buffer: [256]u8 = undefined;
    var writer = file.writer(io, &buffer);
    try writer.interface.print("total {d}\n", .{total});
}

// ZIG-CORE-06
fn logLine(io: Io, file: Io.File, text: []const u8) !void {
    var buffer: [64]u8 = undefined;
    var writer = file.writer(io, &buffer);
    try writer.interface.print("{s}\n", .{text});
    try writer.interface.flush();
}
pub fn logOrder(io: Io, file: Io.File) !void {
    try logLine(io, file, "order opened");
    try logLine(io, file, "order paid");
}

// ZIG-CORE-07
pub fn writeStock(io: Io, file: Io.File, count: u32) !void {
    var buffer: [64]u8 = undefined;
    const file_writer = file.writer(io, &buffer);
    var out = file_writer.interface;
    try out.print("stock {d}\n", .{count});
    try out.flush();
}

// ZIG-CORE-08
pub fn countLines(reader: *Io.Reader) usize {
    var lines: usize = 0;
    while (reader.takeDelimiterExclusive('\n')) |line| {
        if (line.len > 0) lines += 1;
    } else |_| {}
    return lines;
}

// ZIG-CORE-09
fn sendTickets(io: Io, queue: *Io.Queue(u32)) void {
    for (1..5) |id| queue.putOne(io, @intCast(id)) catch return;
}
pub fn sumTickets(io: Io) !u32 {
    var slots: [1]u32 = undefined;
    var queue: Io.Queue(u32) = .init(&slots);
    var sender = io.async(sendTickets, .{ io, &queue });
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
    var b = io.async(loadPrice, .{second});
    return try a.await(io) + try b.await(io);
}

// ZIG-CORE-11
pub fn pollStock(io: Io, polls: *std.atomic.Value(u32)) void {
    while (true) {
        _ = polls.fetchAdd(1, .monotonic);
        io.sleep(.fromMilliseconds(5), .awake) catch {};
    }
}

// ZIG-MEM-01
pub fn invoiceLines(gpa: Allocator, count: usize) ![]const u8 {
    var list: std.ArrayList(u8) = .empty;
    defer list.deinit(gpa);
    for (0..count) |_| try list.appendSlice(gpa, "line\n");
    return list.items;
}

// ZIG-MEM-02
pub const Report = struct {
    arena: std.heap.ArenaAllocator,
    allocator: Allocator,
    pub fn init(gpa: Allocator) Report {
        var arena: std.heap.ArenaAllocator = .init(gpa);
        return .{ .arena = arena, .allocator = arena.allocator() };
    }
};

// ZIG-MEM-03
pub fn repeatFirst(gpa: Allocator, stock: *std.ArrayList(u64), times: usize) !u64 {
    const first = &stock.items[0];
    for (0..times) |_| try stock.append(gpa, 0);
    first.* += times;
    return stock.items[0];
}

// ZIG-MEM-04
pub fn countItems(gpa: Allocator, reader: *Io.Reader) !std.StringHashMapUnmanaged(u32) {
    var counts: std.StringHashMapUnmanaged(u32) = .empty;
    errdefer counts.deinit(gpa);
    while (try reader.takeDelimiter('\n')) |item| {
        const entry = try counts.getOrPutValue(gpa, item, 0);
        entry.value_ptr.* += 1;
    }
    return counts;
}

// ZIG-MEM-05
pub const Order = struct { code: []u8, note: []u8 };
pub fn makeOrder(gpa: Allocator, code: []const u8, note: []const u8) !Order {
    const own_code = try gpa.dupe(u8, code);
    const own_note = try gpa.dupe(u8, note);
    return .{ .code = own_code, .note = own_note };
}
