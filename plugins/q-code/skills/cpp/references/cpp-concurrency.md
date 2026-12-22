# C++ concurrency (CPP-CONC)

Data races, deadlocks and threads that outlive their data. Most of these rules have no machine check: read the code that shares the data. A test build with `-fsanitize=thread` finds races at run time (`cpp-build.md`). Examples are C++17 and leave out the `#include` lines. Rule lines are copies of the rule pack: the pack wins, and a project rule wins over a pack rule. `q code rules cpp --group CONC` adds the lowest standard and the machine check. Examples checked with g++ 13.3 and clang-tidy 18.1.3 (Linux, 2026-12-22).

## Contents

`## Rules`: the list. `## Examples`: one section for each rule code.

## Rules

- CPP-CONC-01 [critical] Data written by one thread and used by another is guarded by one mutex or is `std::atomic`; a plain flag is a data race.
- CPP-CONC-02 [high] A mutex is locked through a named `lock_guard`, `scoped_lock` or `unique_lock` object, never by bare `lock()` and `unlock()` calls.
- CPP-CONC-03 [critical] Two or more mutexes are locked by one `std::scoped_lock`, or always in one documented order.
- CPP-CONC-04 [high] `condition_variable::wait` takes a predicate, and the state the predicate reads changes only under the same mutex.
- CPP-CONC-05 [critical] Every `std::thread` is joined on all paths before its destructor runs; from C++20 use `std::jthread`.
- CPP-CONC-06 [high] No callback, virtual call or other unknown code runs while a lock is held: copy what is needed, unlock, then call.
- CPP-CONC-07 [high] Atomics use the default ordering; a weaker `memory_order` needs a written proof and a measurement.
- CPP-CONC-08 [critical] No hand-written lock-free container: use a mutex, or a tested library the project already has.
- CPP-CONC-09 [high] A check and the action that depends on it run under one lock or as one atomic operation, not as two separately locked calls.
- CPP-CONC-10 [medium] The future returned by `std::async` is kept and read, and the launch policy is named.
- CPP-CONC-11 [critical] An exception does not leave a thread function: catch it there and hand it to the owner (`std::exception_ptr`, a future), or the program ends.

## Examples

### CPP-CONC-01

Bad:
```cpp
struct Worker {
    bool stop = false;                   // set by another thread
    void step();
    void run() { while (!stop) step(); }
};
```
Good:
```cpp
struct Worker {
    std::atomic<bool> stop{false};
    void step();
    void run() { while (!stop.load()) step(); }
};
```

### CPP-CONC-02

Bad:
```cpp
std::mutex m;
std::map<int, std::string> names;
std::string name_of(int id) {
    m.lock();
    std::string s = names.at(id);        // throws: m stays locked
    m.unlock();
    return s;
}
void reset() {
    std::lock_guard<std::mutex>{m};      // unnamed: unlocked again at once
    names.clear();
}
```
Good:
```cpp
std::mutex m;
std::map<int, std::string> names;
std::string name_of(int id) {
    std::lock_guard<std::mutex> lock(m);
    return names.at(id);
}
```

### CPP-CONC-03

From clang-tidy 21, `modernize-use-scoped-lock` proposes `std::scoped_lock` for a `std::lock_guard`; it does not prove the order.

Bad:
```cpp
struct Account { std::mutex m; long balance = 0; };
void transfer(Account& from, Account& to, long amount) {
    std::lock_guard<std::mutex> a(from.m);       // transfer(x, y) against transfer(y, x): deadlock
    std::lock_guard<std::mutex> b(to.m);
    from.balance -= amount;
    to.balance += amount;
}
```
Good:
```cpp
struct Account { std::mutex m; long balance = 0; };
void transfer(Account& from, Account& to, long amount) {
    if (&from == &to) return;                    // one mutex twice in a scoped_lock is undefined
    std::scoped_lock lock(from.m, to.m);
    from.balance -= amount;
    to.balance += amount;
}
```

### CPP-CONC-04

Bad:
```cpp
std::mutex m;
std::condition_variable ready;
std::queue<int> jobs;
int next_job() {
    std::unique_lock<std::mutex> lock(m);
    if (jobs.empty()) ready.wait(lock);  // a wake-up does not mean a job is there
    const int job = jobs.front();
    jobs.pop();
    return job;
}
```
Good:
```cpp
std::mutex m;
std::condition_variable ready;
std::queue<int> jobs;
int next_job() {
    std::unique_lock<std::mutex> lock(m);
    ready.wait(lock, [] { return !jobs.empty(); });
    const int job = jobs.front();
    jobs.pop();
    return job;
}
```

### CPP-CONC-05

Destroying a joinable `std::thread` ends the program. An exception between the start and `join()` is such a path.

Bad:
```cpp
void work();
void run(bool wait) {
    std::thread t(work);
    if (!wait) return;                   // t is still joinable
    t.join();
}
```
Good:
```cpp
void work();
void run() {
    std::thread t(work);
    t.join();                            // nothing that returns or throws in between
}
```

### CPP-CONC-06

Bad:
```cpp
class Bus {
    std::mutex m_;
    std::vector<std::function<void(int)>> subscribers_;
public:
    void publish(int value) {
        std::lock_guard<std::mutex> lock(m_);
        for (const auto& call : subscribers_) call(value);   // a subscriber that calls Bus deadlocks
    }
};
```
Good:
```cpp
class Bus {
    std::mutex m_;
    std::vector<std::function<void(int)>> subscribers_;
public:
    void publish(int value) {
        std::vector<std::function<void(int)>> copy;
        {
            std::lock_guard<std::mutex> lock(m_);
            copy = subscribers_;
        }
        for (const auto& call : copy) call(value);
    }
};
```

### CPP-CONC-07

Bad:
```cpp
std::atomic<bool> ready{false};
int payload = 0;
void produce() { payload = 42; ready.store(true, std::memory_order_relaxed); }
int consume() {
    while (!ready.load(std::memory_order_relaxed)) {}
    return payload;                      // relaxed orders nothing: a race on payload
}
```
Good:
```cpp
std::atomic<bool> ready{false};
int payload = 0;
void produce() { payload = 42; ready.store(true); }
int consume() {
    while (!ready.load()) {}
    return payload;
}
```

### CPP-CONC-08

The textbook stack whose `pop` swaps the head with `compare_exchange` and then deletes the node is wrong: another thread can still read `next` of the node just freed, and a reused address passes the compare (the ABA problem). A correct version needs hazard pointers or epochs.

### CPP-CONC-09

Bad:
```cpp
class Cache {
    std::mutex m_;
    std::map<int, std::string> map_;
public:
    bool has(int key) { std::lock_guard<std::mutex> lock(m_); return map_.count(key) != 0; }
    std::string get(int key) { std::lock_guard<std::mutex> lock(m_); return map_.at(key); }
};
std::string read(Cache& cache, int key) {
    return cache.has(key) ? cache.get(key) : std::string();   // erased in between: at() throws
}
```
Good:
```cpp
class Cache {
    std::mutex m_;
    std::map<int, std::string> map_;
public:
    std::optional<std::string> find(int key) {
        std::lock_guard<std::mutex> lock(m_);
        const auto it = map_.find(key);
        if (it == map_.end()) return std::nullopt;
        return it->second;
    }
};
```

### CPP-CONC-10

A discarded future blocks in its destructor, so the call below is not asynchronous. With no policy the task may run only when `get` is called.

Bad:
```cpp
void flush();
void save() { std::async(std::launch::async, flush); }
```
Good:
```cpp
void flush();
void save() {
    auto done = std::async(std::launch::async, flush);
    done.get();
}
```

### CPP-CONC-11

An exception that leaves the function of a `std::thread` calls `std::terminate`. `std::async` and `std::packaged_task` hand it over through the future.

Bad:
```cpp
void load(const std::string& path);
void run(const std::string& path) {
    std::thread t([&path] { load(path); });      // load throws: the whole program ends
    t.join();
}
```
Good:
```cpp
void load(const std::string& path);
void run(const std::string& path) {
    std::exception_ptr error;
    std::thread t([&path, &error] {
        try { load(path); } catch (...) { error = std::current_exception(); }
    });
    t.join();
    if (error) std::rethrow_exception(error);    // the owner decides; read only after join
}
```
