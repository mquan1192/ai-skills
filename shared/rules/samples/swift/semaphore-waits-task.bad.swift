import Dispatch

protocol Exporter: Sendable {
    func export() async throws
}

func exportNow(_ exporter: any Exporter) {
    let done = DispatchSemaphore(value: 0)
    Task {
        try? await exporter.export()
        done.signal()
    }
    done.wait() // flagged
}

struct Runner {
    let exporter: any Exporter

    func run() -> Bool {
        let gate = DispatchSemaphore(value: 0)
        Task.detached(priority: .high) { [exporter] in
            defer { gate.signal() }
            try? await exporter.export()
        }
        return gate.wait(timeout: .now() + 5) == .success // flagged
    }
}
