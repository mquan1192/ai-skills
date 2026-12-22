import Dispatch

protocol Exporter: Sendable {
    func export() async throws
}

// No DispatchSemaphore(value: 0) and wait() around a Task here.
func exportNow(_ exporter: any Exporter) async throws {
    print("done.signal(), then done.wait()")
    try await exporter.export()
}

// The signal comes from a plain dispatch queue, not from a task.
func readOnQueue(_ queue: DispatchQueue, _ read: @escaping @Sendable () -> Void) {
    let done = DispatchSemaphore(value: 0)
    queue.async {
        read()
        done.signal()
    }
    done.wait()
}

// A semaphore that limits the number of workers, used away from any task.
func limited(_ slots: DispatchSemaphore, _ work: () -> Void) {
    slots.wait()
    defer { slots.signal() }
    work()
}
