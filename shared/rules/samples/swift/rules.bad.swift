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
func submit(_ id: Int, to store: any OrderStore) {
    Task {
        try await store.save(id)
    }
}

// SWIFT-CONC-02
actor StockKeeper {
    private var stock = 10
    private let store: any OrderStore

    init(store: any OrderStore) { self.store = store }

    func take(_ count: Int, for id: Int) async throws {
        guard stock >= count else { throw InputError.soldOut }
        try await store.save(id)
        stock -= count // two callers can pass the guard before this line
    }
}

// SWIFT-CONC-03
func loadRows() async throws -> Data {
    try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Data, any Error>) in
        fetchRows { data, error in
            if let error { continuation.resume(throwing: error) }
            if let data { continuation.resume(returning: data) }
        }
    }
}

// SWIFT-CONC-04
func watchQueue(_ drain: @Sendable () async -> Void) async {
    while true {
        await drain()
        try? await Task.sleep(nanoseconds: 1_000_000_000)
    }
}

// SWIFT-CONC-05
func saveNow(_ id: Int, to store: any OrderStore) {
    let done = DispatchSemaphore(value: 0)
    Task {
        try? await store.save(id)
        done.signal()
    }
    done.wait()
}

// SWIFT-CONC-06
final class PriceCache: @unchecked Sendable {
    private var prices: [Int: Int] = [:]

    func set(_ price: Int, for id: Int) { prices[id] = price }
    func price(for id: Int) -> Int? { prices[id] }
}

// SWIFT-CONC-07
func saveAll(_ ids: [Int], to store: any OrderStore) async throws {
    await withThrowingTaskGroup(of: Void.self) { group in
        for id in ids {
            group.addTask { try await store.save(id) }
        } // no child is read: a failed save goes unseen
    }
}

// SWIFT-CONC-08
@MainActor
final class SalesScreen {
    private(set) var total = 0

    func show(_ amounts: [Int]) {
        Task {
            total = amounts.map(withTax).reduce(0, +) // still on the main actor
        }
    }
}

// SWIFT-CORE-01
func quantity(in fields: [String: Any]) -> Int {
    let text = fields["quantity"] as! String
    return Int(text)!
}

func limits(from data: Data) -> [String: Int] {
    try! JSONDecoder().decode([String: Int].self, from: data)
}

// SWIFT-CORE-02
func kind(of packet: Data) -> UInt8 {
    let body = packet.dropFirst(4)
    return body[0]
}

// SWIFT-CORE-03
func fitsColumn(_ name: String, maxBytes: Int) -> Bool {
    name.count <= maxBytes
}

func fullRange(of text: String) -> NSRange {
    NSRange(location: 0, length: text.count)
}

// SWIFT-CORE-04
func lines(of text: String) -> [Substring] {
    text.split(separator: "\n") // one element when the text has Windows line ends
}

// SWIFT-CORE-05
func importText(_ data: Data) -> String {
    String(decoding: data, as: UTF8.self) // a Shift_JIS file becomes U+FFFD signs
}

// SWIFT-CORE-06
func stamp(_ date: Date) -> String {
    let formatter = DateFormatter()
    formatter.dateFormat = "YYYY-MM-dd"
    return formatter.string(from: date)
}

// SWIFT-CORE-07
func dueDates(from start: Date, months: Int) -> [Date] {
    var dates = [start]
    var last = start
    while dates.count < months, let next = Calendar.current.date(byAdding: .month, value: 1, to: last) {
        dates.append(next) // 31 January, 28 February, 28 March
        last = next
    }
    return dates
}

func nextDay(_ date: Date) -> Date { date.addingTimeInterval(86_400) }

// SWIFT-CORE-08
let unitPrice: Decimal = 19.99 // 19.98999999999999488

func amount(from text: String) -> Decimal? {
    Decimal(string: text) // "1,234" gives 1
}

// SWIFT-CORE-09
func totals(_ orders: [(id: Int, total: Double)]) -> [Int: Int32] {
    Dictionary(uniqueKeysWithValues: orders.map { ($0.id, Int32($0.total)) })
}

// SWIFT-CORE-10
protocol PanelDelegate: AnyObject {
    func panelDidClose()
}

final class Panel {
    var delegate: (any PanelDelegate)?
    private var onClose: (() -> Void)?
    private var openCount = 0

    func open() {
        openCount += 1
        onClose = { self.openCount -= 1 }
    }
}
