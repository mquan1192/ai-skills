# C++ core: values and types (CPP-CORE)

Undefined behaviour that sits in plain values: reads before a write, integer range, casts, bounds, empty handles. Examples are C++17 and leave out the `#include` lines. Rule lines are copies of the rule pack: the pack wins, and a project rule wins over a pack rule. `q code rules cpp --group CORE` adds the lowest standard and the machine check. Examples checked with g++ 13.3 and clang-tidy 18.1.3 (Linux, 2026-12-22).

## Contents

`## Rules`: the list. `## Examples`: one section for each rule code.

## Rules

- CPP-CORE-01 [critical] Every local variable and data member has a value before its first read.
- CPP-CORE-02 [critical] Signed arithmetic on values from outside cannot overflow: check the range, or widen the operands before the operation.
- CPP-CORE-03 [high] An unsigned counter or size never goes below zero: test before subtracting, and count down with `i-- > 0`.
- CPP-CORE-04 [high] A conversion that can lose value or sign is an explicit cast placed after a range check.
- CPP-CORE-05 [high] Casts are named; no C-style cast, and no `reinterpret_cast` or `const_cast` to read or write an object as another type.
- CPP-CORE-06 [critical] An index, offset or length that comes from outside the function is checked against the size before the access.
- CPP-CORE-07 [high] A pointer, `std::optional` or iterator that may be empty is tested before `*`, `->` or `value()` reads it.
- CPP-CORE-08 [high] A moved-from object is only assigned to, put back to a known state (`clear()`, `reset()`) or destroyed.
- CPP-CORE-09 [high] A polymorphic object is passed by reference or pointer and is never copied through its base type.
- CPP-CORE-10 [high] A `std::string_view` is not passed as a C string: `data()` need not end with a null character; make a `std::string` first.

## Examples

### CPP-CORE-01

Bad:
```cpp
struct Reading { int value; bool valid; };
Reading make() { Reading r; r.value = 1; return r; }   // r.valid is never set
int sum(const int* p, int n) {
    int total;
    for (int i = 0; i < n; ++i) total += p[i];
    return total;
}
```
Good:
```cpp
struct Reading { int value = 0; bool valid = false; };
Reading make() { Reading r; r.value = 1; return r; }
int sum(const int* p, int n) {
    int total = 0;
    for (int i = 0; i < n; ++i) total += p[i];
    return total;
}
```

### CPP-CORE-02

Signed overflow is undefined, so the compiler may remove a test written after it. A test build with `-fsanitize=undefined` reports the overflow at run time (`cpp-build.md`).

Bad:
```cpp
std::int64_t total_bytes(std::int32_t count, std::int32_t size) {
    return count * size;                 // multiplied as 32-bit, widened too late
}
```
Good:
```cpp
std::int64_t total_bytes(std::int32_t count, std::int32_t size) {
    return std::int64_t{count} * size;
}
```

### CPP-CORE-03

`-Wextra` (`-Wtype-limits`) reports the comparison below.

Bad:
```cpp
int last_negative(const std::vector<int>& v) {
    for (std::size_t i = v.size() - 1; i >= 0; --i)    // always true; wraps on an empty vector
        if (v[i] < 0) return static_cast<int>(i);
    return -1;
}
```
Good:
```cpp
int last_negative(const std::vector<int>& v) {
    for (std::size_t i = v.size(); i-- > 0;)
        if (v[i] < 0) return static_cast<int>(i);
    return -1;
}
```

### CPP-CORE-04

Bad:
```cpp
int to_ms(double seconds) { return seconds * 1000; }
int count(const std::vector<int>& v) { return v.size(); }
```
Good:
```cpp
std::optional<int> count(const std::vector<int>& v) {
    const auto max = static_cast<std::size_t>(std::numeric_limits<int>::max());
    if (v.size() > max) return std::nullopt;
    return static_cast<int>(v.size());
}
```
From C++20, `std::in_range<int>(v.size())` is the range test.

### CPP-CORE-05

Reading a `float` through a `std::uint32_t*` breaks the aliasing rule even when the sizes match.

Bad:
```cpp
std::uint32_t bits(float f) { return *(std::uint32_t*)&f; }
std::uint32_t bits2(float f) { return *reinterpret_cast<std::uint32_t*>(&f); }
void wipe(const std::string& s) { const_cast<std::string&>(s).clear(); }
```
Good:
```cpp
std::uint32_t bits(float f) {
    static_assert(sizeof(std::uint32_t) == sizeof f);
    std::uint32_t u = 0;
    std::memcpy(&u, &f, sizeof u);       // C++20: std::bit_cast<std::uint32_t>(f)
    return u;
}
```

### CPP-CORE-06

`operator[]` does no check. Pass a buffer together with its length (a container, a pointer and a size, `std::span` from C++20).

Bad:
```cpp
int field(const std::vector<int>& row, int col) { return row[col]; }
```
Good:
```cpp
std::optional<int> field(const std::vector<int>& row, int col) {
    if (col < 0 || static_cast<std::size_t>(col) >= row.size()) return std::nullopt;
    return row[static_cast<std::size_t>(col)];
}
```

### CPP-CORE-07

Bad:
```cpp
int port(const std::optional<int>& configured) { return *configured; }
```
Good:
```cpp
int port(const std::optional<int>& configured) { return configured.value_or(8080); }
int size_of(const std::map<int, std::string>& names, int id) {
    const auto it = names.find(id);
    return it == names.end() ? 0 : static_cast<int>(it->second.size());
}
```

### CPP-CORE-08

`clear()`, `reset()` or a new value makes the object usable again. A read before that is the fault.

Bad:
```cpp
void enqueue(std::vector<std::string>& queue, std::string job) {
    queue.push_back(std::move(job));
    std::printf("queued %s\n", job.c_str());    // job was moved from
}
```
Good:
```cpp
void enqueue(std::vector<std::string>& queue, std::string job) {
    std::printf("queued %s\n", job.c_str());
    queue.push_back(std::move(job));
}
```

### CPP-CORE-09

Bad:
```cpp
struct Event { virtual ~Event() = default; virtual int kind() const { return 0; } };
struct KeyEvent : Event { int key = 0; int kind() const override { return 1; } };
Event snapshot(const KeyEvent& e) { return e; }        // the copy is an Event: key and kind() are lost
```
Good:
```cpp
struct Event { virtual ~Event() = default; virtual int kind() const { return 0; } };
struct KeyEvent : Event { int key = 0; int kind() const override { return 1; } };
std::unique_ptr<Event> snapshot(const KeyEvent& e) { return std::make_unique<KeyEvent>(e); }
```

### CPP-CORE-10

A view can be a part of a longer text, or have no null character after it at all: a C function reads on past its end. For text use a `std::string`, or `"%.*s"` with the size; for a number use `std::from_chars`, which takes the end.

Bad:
```cpp
std::FILE* open_first(std::string_view line) {
    const std::string_view name = line.substr(0, line.find(' '));
    return std::fopen(name.data(), "rb");       // for "a.txt b.txt" it looks for a file "a.txt b.txt"
}
```
Good:
```cpp
std::FILE* open_first(std::string_view line) {
    const std::string name(line.substr(0, line.find(' ')));
    return std::fopen(name.c_str(), "rb");
}
```
