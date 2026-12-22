Checked with Swift 6.4.4 (Swift 6 language mode) and SwiftLint 0.65.1 on Linux, 2026-12-22.

# Swift: ten faults with Bad / Good pairs

A code such as `SWIFT-CONC-02` names a rule of the pack: `q code rules swift --code SWIFT-CONC-02` prints it. "Found by" names the check that reports the fault; "the scan" is `q code lang-scan --lang swift`; `read` means that only a reader finds it. All Bad blocks compile in Swift 6 mode, and only the first one gives a warning. Nothing ran on an Apple system. A project rule wins over this file.

## Contents

1 lost error · 2 actor after an `await` · 3 continuation · 4 polling loop · 5 task group · 6 index of a slice · 7 Windows line ends · 8 year in a date format · 9 series of months · 10 `Decimal` from a literal

## Pairs

### 1. `SWIFT-CONC-01`: an error thrown inside `Task { }` is seen by nobody

```swift
// Bad: a failed save leaves no trace
func submit(_ id: Int, save: @escaping @Sendable (Int) async throws -> Void) {
    Task { try await save(id) }
}
```

```swift
// Good: the closure ends every error itself; a cancel is not a failure
func submit(
    _ id: Int, save: @escaping @Sendable (Int) async throws -> Void,
    onError: @escaping @Sendable (any Error) -> Void
) {
    Task {
        do { try await save(id) } catch is CancellationError {} catch { onError(error) }
    }
}
```

`_ = Task { … }` silences both checks and still loses the error. Found by: swiftc `NoUseUnstructuredThrowingTask`, SwiftLint `unhandled_throwing_task` (opt-in).

### 2. `SWIFT-CONC-02`: other calls run on an actor while it waits

```swift
// Bad: two orders of 10 pass the guard, and 20 are sold from a stock of 10
struct SoldOut: Error {}

actor Stock {
    private(set) var count = 10

    func take(_ n: Int, save: @Sendable () async throws -> Void) async throws {
        guard count >= n else { throw SoldOut() }
        try await save()
        count -= n
    }
}
```

```swift
// Good: take first, give back when the save fails
struct SoldOut: Error {}

actor Stock {
    private(set) var count = 10

    func take(_ n: Int, save: @Sendable () async throws -> Void) async throws {
        guard count >= n else { throw SoldOut() }
        count -= n
        do { try await save() } catch { count += n; throw error }
    }
}
```

Found by: read.

### 3. `SWIFT-CONC-03`: a continuation is resumed once on every path

```swift
// Bad: with neither data nor error the caller waits for ever; with both the program ends
import Foundation

func load(_ fetch: (@escaping @Sendable (Data?, (any Error)?) -> Void) -> Void) async throws -> Data {
    try await withCheckedThrowingContinuation { next in
        fetch { data, error in
            if let error { next.resume(throwing: error) }
            if let data { next.resume(returning: data) }
        }
    }
}
```

```swift
// Good
import Foundation

struct NoAnswer: Error {}

func load(_ fetch: (@escaping @Sendable (Data?, (any Error)?) -> Void) -> Void) async throws -> Data {
    try await withCheckedThrowingContinuation { next in
        fetch { data, error in
            if let data { next.resume(returning: data) } else { next.resume(throwing: error ?? NoAnswer()) }
        }
    }
}
```

Found by: read.

### 4. `SWIFT-CONC-04`: `try?` before `Task.sleep` turns a cancelled loop into a busy loop

```swift
// Bad: after a cancel the sleep returns at once, and the loop never ends
func poll(_ read: @Sendable () async -> Void) async {
    while true {
        await read()
        try? await Task.sleep(for: .seconds(1))
    }
}
```

```swift
// Good: the error of the sleep ends the loop
func poll(_ read: @Sendable () async -> Void) async throws {
    while true {
        await read()
        try await Task.sleep(for: .seconds(1))
    }
}
```

Found by: the scan `sleep-loop-no-cancel`, or read.

### 5. `SWIFT-CONC-07`: a throwing task group drops the errors that nobody reads

```swift
// Bad: returns without an error when a save failed
func saveAll(_ ids: [Int], save: @escaping @Sendable (Int) async throws -> Void) async throws {
    await withThrowingTaskGroup(of: Void.self) { group in
        for id in ids { group.addTask { try await save(id) } }
    }
}
```

```swift
// Good: the first error cancels the other saves and is thrown
func saveAll(_ ids: [Int], save: @escaping @Sendable (Int) async throws -> Void) async throws {
    try await withThrowingTaskGroup(of: Void.self) { group in
        for id in ids { group.addTask { try await save(id) } }
        try await group.waitForAll()
    }
}
```

Found by: read. A warning that `try` before the group covers no throwing call is a hint.

### 6. `SWIFT-CORE-02`: a slice keeps the indices of its base

```swift
// Bad: the program ends, because the first index of body is 4
import Foundation

func kind(of packet: Data) -> UInt8? {
    let body = packet.dropFirst(4)
    return body.isEmpty ? nil : body[0]
}
```

```swift
// Good
import Foundation

func kind(of packet: Data) -> UInt8? {
    packet.dropFirst(4).first
}
```

For other positions copy the slice first: `Data(slice)` starts at 0. The same holds for `Array`. Found by: read.

### 7. `SWIFT-CORE-04`: `\r\n` is one `Character`

```swift
// Bad: a file with Windows line ends comes back as one line
func lines(_ text: String) -> [Substring] {
    text.split(separator: "\n")
}
```

```swift
// Good
func lines(_ text: String) -> [Substring] {
    text.split(whereSeparator: \.isNewline)
}
```

Both forms drop empty lines; `omittingEmptySubsequences: false` keeps them. Found by: read.

### 8. `SWIFT-CORE-06`: `YYYY` is the year of the week

```swift
// Bad: 31 December 2026 becomes 2027-12-31
import Foundation

func stamp(_ date: Date, in zone: TimeZone) -> String {
    let format = DateFormatter()
    format.dateFormat = "YYYY-MM-dd"
    return format.string(from: date)
}
```

```swift
// Good: the calendar year, a fixed locale, and the zone of the business
import Foundation

func stamp(_ date: Date, in zone: TimeZone) -> String {
    let format = DateFormatter()
    format.locale = Locale(identifier: "en_US_POSIX")
    format.timeZone = zone
    format.dateFormat = "yyyy-MM-dd"
    return format.string(from: date)
}
```

Without the fixed locale, a user with the Buddhist calendar gets 2569. Found by: the scan `week-year-format`, or read.

### 9. `SWIFT-CORE-07`: a month added to the last date drifts

```swift
// Bad: 31 January, 28 February, 28 March
import Foundation

func dueDates(from first: Date, count: Int, _ calendar: Calendar) -> [Date] {
    var dates = [first]
    while dates.count < count {
        dates.append(calendar.date(byAdding: .month, value: 1, to: dates.last!)!)
    }
    return dates
}
```

```swift
// Good: 31 January, 28 February, 31 March
import Foundation

func dueDates(from first: Date, count: Int, _ calendar: Calendar) -> [Date] {
    (0..<count).compactMap { calendar.date(byAdding: .month, value: $0, to: first) }
}
```

Set `calendar.timeZone`. A day is `.day`, not 86400 seconds. Found by: read.

### 10. `SWIFT-CORE-08`: a `Decimal` literal goes through `Double`

```swift
// Bad: the price is 19.98999999999999488, and the text "1,234" gives 1
import Foundation

let unitPrice: Decimal = 19.99

func amount(_ text: String) -> Decimal? {
    Decimal(string: text)
}
```

```swift
// Good: whole numbers, and the whole text is checked first
import Foundation

let unitPrice = Decimal(1999) / 100

func amount(_ text: String) -> Decimal? {
    let plain = #"^[0-9]+(\.[0-9]+)?$"#
    guard text.range(of: plain, options: .regularExpression) != nil else { return nil }
    return Decimal(string: text)
}
```

Found by: the scan `decimal-float-literal` for the literal; the text needs a reader.
