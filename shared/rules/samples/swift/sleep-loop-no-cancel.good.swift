func watchQueue(_ drain: @Sendable () async -> Void) async throws {
    // Not while true { try? await Task.sleep(...) }: that hides the cancellation.
    while true {
        await drain()
        try await Task.sleep(nanoseconds: 1_000_000_000)
    }
}

func watchUntilCancelled(_ drain: @Sendable () async -> Void) async {
    while !Task.isCancelled {
        await drain()
        try? await Task.sleep(for: .seconds(1))
    }
}

func poll(_ isReady: @Sendable () async -> Bool) async -> Bool {
    while true {
        if await isReady() { return true }
        try? await Task.sleep(for: .milliseconds(50))
        if Task.isCancelled { return false }
    }
}

func pauseOnce(_ names: [String]) async {
    var rest = names
    while let name = rest.popLast() {
        print(name, "try? await Task.sleep")
    }
    try? await Task.sleep(for: .seconds(1))
}
