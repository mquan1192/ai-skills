import Foundation

enum InputError: Error { case invalid, soldOut }

protocol OrderStore: Sendable {
    func save(_ id: Int) async throws
}

func fetchRows(_ done: @escaping @Sendable (Data?, (any Error)?) -> Void) {
    DispatchQueue.global().async { done(nil, nil) }
}

nonisolated func withTax(_ amount: Int) -> Int { amount + amount / 10 }

// SWIFT-CONC-01
func submit(
    _ id: Int, to store: any OrderStore, onError: @escaping @Sendable (any Error) -> Void
) -> Task<Void, Never> {
    Task {
        do {
            try await store.save(id)
        } catch {
            onError(error)
        }
    }
}

// SWIFT-CONC-02
actor StockKeeper {
    private var stock = 10
    private let store: any OrderStore

    init(store: any OrderStore) { self.store = store }

    func take(_ count: Int, for id: Int) async throws {
        guard stock >= count else { throw InputError.soldOut }
        stock -= count
        do {
            try await store.save(id)
        } catch {
            stock += count
            throw error
        }
    }
}

// SWIFT-CONC-03
func loadRows() async throws -> Data {
    try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Data, any Error>) in
        fetchRows { data, error in
            if let data {
                continuation.resume(returning: data)
            } else {
                continuation.resume(throwing: error ?? InputError.invalid)
            }
        }
    }
}

// SWIFT-CONC-04
func watchQueue(_ drain: @Sendable () async -> Void) async throws {
    while true {
        await drain()
        try await Task.sleep(nanoseconds: 1_000_000_000)
    }
}

// SWIFT-CONC-05
func saveNow(_ id: Int, to store: any OrderStore) async throws {
    try await store.save(id)
}

// SWIFT-CONC-06
final class PriceCache: @unchecked Sendable {
    private let lock = NSLock() // guards prices
    private var prices: [Int: Int] = [:]

    func set(_ price: Int, for id: Int) { lock.withLock { prices[id] = price } }
    func price(for id: Int) -> Int? { lock.withLock { prices[id] } }
}

// SWIFT-CONC-07
func saveAll(_ ids: [Int], to store: any OrderStore) async throws {
    try await withThrowingTaskGroup(of: Void.self) { group in
        for id in ids {
            group.addTask { try await store.save(id) }
        }
        try await group.waitForAll()
    }
}

// SWIFT-CONC-08
@concurrent
func totalWithTax(_ amounts: [Int]) async -> Int {
    amounts.map(withTax).reduce(0, +)
}

@MainActor
final class SalesScreen {
    private(set) var total = 0

    func show(_ amounts: [Int]) async {
        total = await totalWithTax(amounts)
    }
}

// SWIFT-CORE-01
func quantity(in fields: [String: Any]) throws -> Int {
    guard let text = fields["quantity"] as? String, let value = Int(text) else {
        throw InputError.invalid
    }
    return value
}

func limits(from data: Data) throws -> [String: Int] {
    try JSONDecoder().decode([String: Int].self, from: data)
}

// SWIFT-CORE-02
func kind(of packet: Data) throws -> UInt8 {
    let body = packet.dropFirst(4)
    guard !body.isEmpty else { throw InputError.invalid }
    return body[body.startIndex]
}

// SWIFT-CORE-03
func fitsColumn(_ name: String, maxBytes: Int) -> Bool {
    name.utf8.count <= maxBytes
}

func fullRange(of text: String) -> NSRange {
    NSRange(text.startIndex..., in: text)
}

// SWIFT-CORE-04
func lines(of text: String) -> [Substring] {
    text.split(whereSeparator: \.isNewline)
}

// SWIFT-CORE-05
func importText(_ data: Data) throws -> String {
    guard let text = String(bytes: data, encoding: .shiftJIS) else { throw InputError.invalid }
    return text
}

// SWIFT-CORE-06
func stamp(_ date: Date, in zone: TimeZone) -> String {
    let formatter = DateFormatter()
    formatter.locale = Locale(identifier: "en_US_POSIX")
    formatter.timeZone = zone
    formatter.dateFormat = "yyyy-MM-dd"
    return formatter.string(from: date)
}

// SWIFT-CORE-07
func gregorian(in zone: TimeZone) -> Calendar {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = zone
    return calendar
}

func dueDates(from start: Date, months: Int, in zone: TimeZone) -> [Date] {
    (0..<months).compactMap { step in // 31 January, 28 February, 31 March
        gregorian(in: zone).date(byAdding: .month, value: step, to: start)
    }
}

func nextDay(_ date: Date, in zone: TimeZone) -> Date? {
    gregorian(in: zone).date(byAdding: .day, value: 1, to: date)
}

// SWIFT-CORE-08
let unitPrice = Decimal(1999) / 100

func amount(from text: String) throws -> Decimal {
    let wellFormed = text.range(of: #"^[0-9]+(\.[0-9]+)?$"#, options: .regularExpression) != nil
    guard wellFormed, let value = Decimal(string: text) else { throw InputError.invalid }
    return value
}

// SWIFT-CORE-09
func totals(_ orders: [(id: Int, total: Double)]) throws -> [Int: Int32] {
    let pairs = try orders.map { order -> (Int, Int32) in
        guard let total = Int32(exactly: order.total.rounded()) else { throw InputError.invalid }
        return (order.id, total)
    }
    return Dictionary(pairs, uniquingKeysWith: { _, last in last })
}

// SWIFT-CORE-10
protocol PanelDelegate: AnyObject {
    func panelDidClose()
}

final class Panel {
    weak var delegate: (any PanelDelegate)?
    private var onClose: (() -> Void)?
    private var openCount = 0

    func open() {
        openCount += 1
        onClose = { [weak self] in self?.openCount -= 1 }
    }
}
