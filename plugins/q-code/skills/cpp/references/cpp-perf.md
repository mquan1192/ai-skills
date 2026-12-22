beta: no check command yet

# C++ speed (CPP-PERF)

Copies and allocations a compiler cannot remove for you. These rules are defaults for new code, not reasons to rewrite code that works: a change made for speed follows CPP-PERF-07 and the perf skill. Examples are C++17 and leave out the `#include` lines. Rule lines are copies of the rule pack: the pack wins, and a project rule wins over a pack rule. `q code rules cpp --group PERF` adds the lowest standard and the machine check. Examples checked with g++ 13.1 and clang-tidy 19.1.5 (Windows, 2026-12-22).

## Contents

`## Rules`: the list. `## Examples`: one section for each rule code.

## Rules

- CPP-PERF-01 [medium] A parameter that is only read and is costly to copy is taken by `const&`.
- CPP-PERF-02 [medium] A range-`for` over elements that are costly to copy binds them by `const auto&`, or by `auto&` to change them.
- CPP-PERF-03 [medium] A local is returned by name without `std::move`, and `std::move` is not applied to a `const` object.
- CPP-PERF-04 [medium] A container whose final size is known calls `reserve` before the loop that fills it.
- CPP-PERF-05 [medium] Text built in a loop is appended to one string with `+=` or `append`, not rebuilt with `a = a + b`.
- CPP-PERF-06 [medium] Output in a loop ends lines with `'\n'`, not `std::endl`, which flushes the stream each time.
- CPP-PERF-07 [medium] A speed change comes with a measurement before and after on an optimised build; no SIMD, custom allocator or lock-free code without one.

## Examples

### CPP-PERF-01

Text that is only read can also be a `std::string_view`. A parameter the function keeps is taken by value and moved into place.

Bad:
```cpp
std::size_t total(std::vector<std::string> names) {
    std::size_t n = 0;
    for (const auto& name : names) n += name.size();
    return n;
}
```
Good:
```cpp
std::size_t total(const std::vector<std::string>& names) {
    std::size_t n = 0;
    for (const auto& name : names) n += name.size();
    return n;
}
```

### CPP-PERF-02

Bad:
```cpp
std::size_t longest(const std::vector<std::string>& names) {
    std::size_t n = 0;
    for (auto name : names) n = std::max(n, name.size());     // one string copy per element
    return n;
}
```
Good:
```cpp
std::size_t longest(const std::vector<std::string>& names) {
    std::size_t n = 0;
    for (const auto& name : names) n = std::max(n, name.size());
    return n;
}
```

### CPP-PERF-03

`return std::move(local)` blocks copy elision. Moving a `const` object compiles and copies.

Bad:
```cpp
std::vector<int> evens(const std::vector<int>& v) {
    std::vector<int> out;
    for (int x : v) if (x % 2 == 0) out.push_back(x);
    return std::move(out);
}
void keep(std::vector<std::string>& all, const std::string name) {
    all.push_back(std::move(name));      // const: this is a copy
}
```
Good:
```cpp
std::vector<int> evens(const std::vector<int>& v) {
    std::vector<int> out;
    for (int x : v) if (x % 2 == 0) out.push_back(x);
    return out;
}
void keep(std::vector<std::string>& all, std::string name) {
    all.push_back(std::move(name));
}
```

### CPP-PERF-04

Bad:
```cpp
std::vector<int> squares(int n) {
    std::vector<int> out;
    for (int i = 0; i < n; ++i) out.push_back(i * i);
    return out;
}
```
Good:
```cpp
std::vector<int> squares(int n) {
    std::vector<int> out;
    if (n > 0) out.reserve(static_cast<std::size_t>(n));
    for (int i = 0; i < n; ++i) out.push_back(i * i);
    return out;
}
```

### CPP-PERF-05

Bad:
```cpp
std::string join(const std::vector<std::string>& parts) {
    std::string out;
    for (const auto& part : parts) out = out + part + ",";    // a new string on every turn
    return out;
}
```
Good:
```cpp
std::string join(const std::vector<std::string>& parts) {
    std::string out;
    for (const auto& part : parts) {
        out += part;
        out += ',';
    }
    return out;
}
```

### CPP-PERF-06

Bad:
```cpp
void dump(const std::vector<int>& v) {
    for (int x : v) std::cout << x << std::endl;
}
```
Good:
```cpp
void dump(const std::vector<int>& v) {
    for (int x : v) std::cout << x << '\n';
}
```

### CPP-PERF-07

How to measure:

1. Build with optimisation (`-O2`, or the project's Release configuration). A debug build measures the wrong program.
2. Run the same input several times before and after the change. Report the median and the spread.
3. Profile first when the slow place is not known. The perf skill has the steps.

A change that the measurement does not support is taken out again. Intrinsics, a custom allocator, `alignas` against false sharing and branch hints make code harder to change, so each needs a number that justifies it.
