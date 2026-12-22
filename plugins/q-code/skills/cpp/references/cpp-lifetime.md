# C++ lifetime and ownership (CPP-LIFE)

Who owns an object, when it dies, and what still points at it afterwards. Examples are C++17 unless marked and leave out the `#include` lines. Rule lines are copies of the rule pack: the pack wins, and a project rule wins over a pack rule. `q code rules cpp --group LIFE` adds the lowest standard and the machine check. Examples checked with g++ 13.3 and clang-tidy 18.1.3 (Linux, 2026-12-22).

## Contents

`## Rules`: the list. `## Examples`: one section for each rule code.

## Rules

- CPP-LIFE-01 [high] Ownership is a value, a container or a smart pointer; no bare `new` or `delete` outside a class written to own that resource.
- CPP-LIFE-02 [high] Every resource (file, handle, lock, C allocation) is released by the destructor of its owner, not by a call on each exit path.
- CPP-LIFE-03 [high] A class that declares a destructor, a copy or a move operation declares or deletes all five; a class that owns nothing declares none.
- CPP-LIFE-04 [critical] A base class with virtual functions has a virtual destructor, or a protected one when objects are never deleted through it.
- CPP-LIFE-05 [critical] No reference, pointer, `string_view` or `span` to a local or a temporary is returned or stored beyond its lifetime.
- CPP-LIFE-06 [critical] No iterator, pointer or reference into a container is used after a call that can reallocate or erase its elements.
- CPP-LIFE-07 [critical] A lambda that can run after its scope ends (thread, callback, stored function) captures by value or by move, not by reference.
- CPP-LIFE-08 [high] Destructors, move operations and `swap` do not throw; move constructors and move assignments are `noexcept`.
- CPP-LIFE-09 [medium] A `shared_ptr` cycle is broken with `weak_ptr`, and a raw pointer starts one control block only.
- CPP-LIFE-10 [critical] A coroutine takes its arguments by value and a coroutine lambda captures nothing: both can outlive what they refer to.
- CPP-LIFE-11 [high] A constructor or destructor calls no virtual function of its own class: the override of the derived class does not run.

## Examples

### CPP-LIFE-01

A framework that owns children through a parent pointer (Qt) is the project's convention: the reviewer drops those candidates.

Bad:
```cpp
struct Image { int width = 0; };
Image* load(int width) {
    Image* img = new Image;
    if (width <= 0) return nullptr;      // leak
    img->width = width;
    return img;
}
```
Good:
```cpp
struct Image { int width = 0; };
std::unique_ptr<Image> load(int width) {
    auto img = std::make_unique<Image>();
    if (width <= 0) return nullptr;
    img->width = width;
    return img;
}
```

### CPP-LIFE-02

Bad:
```cpp
bool read_header(const char* path, char* out, std::size_t n) {
    std::FILE* f = std::fopen(path, "rb");
    if (f == nullptr) return false;
    if (std::fread(out, 1, n, f) != n) return false;   // f stays open
    std::fclose(f);
    return true;
}
char* scratch(std::size_t n) { return static_cast<char*>(std::malloc(n)); }
```
Good:
```cpp
struct FileClose { void operator()(std::FILE* f) const { std::fclose(f); } };
using File = std::unique_ptr<std::FILE, FileClose>;
bool read_header(const char* path, char* out, std::size_t n) {
    File f(std::fopen(path, "rb"));
    return f != nullptr && std::fread(out, 1, n, f.get()) == n;
}
std::vector<char> scratch(std::size_t n) { return std::vector<char>(n); }
```

### CPP-LIFE-03

Bad:
```cpp
class Buffer {
public:
    explicit Buffer(std::size_t n) : data_(new char[n]) {}
    ~Buffer() { delete[] data_; }        // a copy deletes the same block twice
private:
    char* data_;
};
```
Good:
```cpp
class Buffer {
public:
    explicit Buffer(std::size_t n) : data_(n) {}
private:
    std::vector<char> data_;             // nothing to declare
};
```

### CPP-LIFE-04

Bad:
```cpp
struct Shape { virtual double area() const = 0; };
struct Polygon : Shape {
    std::vector<double> points;
    double area() const override { return 0.0; }
};
void drop(Shape* s) { delete s; }        // ~Polygon never runs
struct Logger { virtual void write(int) {} };
void close(Logger* log) { delete log; }  // the same fault with a base that is not abstract
```
Good:
```cpp
struct Shape {
    virtual ~Shape() = default;
    virtual double area() const = 0;
};
void drop(std::unique_ptr<Shape> s) { s.reset(); }
```

### CPP-LIFE-05

A view is a parameter or a short-lived local. A member or a container element that outlives the call owns its data.

Bad:
```cpp
std::string_view lower_ext(const std::string& path) {
    std::string ext = path.substr(path.find('.'));
    return ext;                                  // view of a dead local
}
void log_path(const std::string& dir) {
    std::string_view path = dir + "/app.log";    // the temporary dies at the semicolon
    std::cout << path << '\n';
}
```
Good:
```cpp
std::string lower_ext(const std::string& path) { return path.substr(path.find('.')); }
void log_path(const std::string& dir) {
    const std::string path = dir + "/app.log";
    std::puts(path.c_str());
}
```

### CPP-LIFE-06

Bad:
```cpp
void drop_zeros(std::vector<int>& v) {
    for (auto it = v.begin(); it != v.end(); ++it)
        if (*it == 0) v.erase(it);       // it is invalid after erase
}
void repeat_first(std::vector<int>& v) {
    const int& first = v.front();
    v.push_back(first + 1);              // may reallocate
    v.push_back(first);                  // first may dangle
}
```
Good:
```cpp
void drop_zeros(std::vector<int>& v) {
    v.erase(std::remove(v.begin(), v.end(), 0), v.end());   // C++20: std::erase(v, 0)
}
void repeat_first(std::vector<int>& v) {
    const int first = v.front();
    v.push_back(first + 1);
    v.push_back(first);
}
```

### CPP-LIFE-07

A captured `this` is a reference too: the object must outlive every call.

Bad:
```cpp
std::function<int()> counter() {
    int n = 0;
    return [&n] { return ++n; };         // n is gone when the function runs
}
```
Good:
```cpp
std::function<int()> counter() {
    return [n = 0]() mutable { return ++n; };
}
```

### CPP-LIFE-08

`std::vector` copies its elements on growth when their move constructor is not `noexcept`. An exception that leaves a destructor ends the program.

Bad:
```cpp
struct Packet {
    std::vector<char> body;
    Packet() = default;
    Packet(Packet&& other) : body(std::move(other.body)) {}
    ~Packet() { if (body.empty()) throw std::logic_error("empty packet"); }
};
```
Good:
```cpp
struct Packet {
    std::vector<char> body;              // the implicit move operations are noexcept
};
```

### CPP-LIFE-09

Two `shared_ptr` built from the same raw pointer delete it twice: copy the first one, or use `std::make_shared` and `shared_from_this`.

Bad:
```cpp
struct Node {
    std::shared_ptr<Node> next;
    std::shared_ptr<Node> prev;          // a <-> b is never freed
};
```
Good:
```cpp
struct Node {
    std::shared_ptr<Node> next;
    std::weak_ptr<Node> prev;
};
```

### CPP-LIFE-10

C++20. `Task` stands for the project's coroutine type.

Bad:
```cpp
Task send(const std::string& message) {
    co_await std::suspend_always{};
    std::puts(message.c_str());          // the caller's string may be gone
}
Task start(int id) {
    auto job = [id]() -> Task { co_await std::suspend_always{}; std::printf("%d\n", id); };
    return job();                        // the closure dies here and the coroutine still reads id
}
```
Good:
```cpp
Task send(std::string message) {
    co_await std::suspend_always{};
    std::puts(message.c_str());
}
Task start(int id) {
    auto job = [](int n) -> Task { co_await std::suspend_always{}; std::printf("%d\n", n); };
    return job(id);
}
```

### CPP-LIFE-11

While the constructor of the base runs, the object is still a base: the call takes the base version, or ends the program when that one is pure virtual. Build the object first, then call: a factory function does both. `clang-analyzer-optin.cplusplus.VirtualCall` reports a direct call.
