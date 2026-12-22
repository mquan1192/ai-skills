func watchQueue(_ drain: @Sendable () async -> Void) async {
    while true {
        await drain()
        try? await Task.sleep(nanoseconds: 1_000_000_000) // flagged
    }
}

func waitUntilReady(_ isReady: @Sendable () async -> Bool) async {
    while await !isReady() {
        try? await Task.sleep(for: .milliseconds(50)) // flagged
    }
}
