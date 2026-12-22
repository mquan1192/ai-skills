// Sample for scan pattern bare-new-delete (CPP-LIFE-01): no line may be flagged.
// A comment that says new Frame and delete frame is not code.
#include <cstddef>
#include <memory>
#include <new>
#include <string>
#include <vector>

struct Frame {
    int width = 0;
    Frame() = default;
    Frame(const Frame&) = delete;
    Frame& operator=(const Frame&) = delete;
    static void* operator new(std::size_t size) { return ::operator new(size); }
    static void operator delete(void* block) { ::operator delete(block); }
};

std::unique_ptr<Frame> make_frame(int width) {
    auto frame = std::make_unique<Frame>();
    frame->width = width;
    return frame;
}

std::vector<char> make_buffer(std::size_t size) {
    return std::vector<char>(size);
}

std::string describe(bool is_new, int renew_count) {
    const std::string text = "new Frame; delete frame;";
    return is_new && renew_count > 0 ? text : std::string();
}
