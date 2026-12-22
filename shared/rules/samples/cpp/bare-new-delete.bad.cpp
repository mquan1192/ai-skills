// Sample for scan pattern bare-new-delete (CPP-LIFE-01): every marked line must be flagged.
#include <cstddef>

struct Frame {
    int width = 0;
};

Frame* make_frame(int width) {
    Frame* frame = new Frame;            // flagged
    frame->width = width;
    return frame;
}

char* make_buffer(std::size_t size) {
    return new char[size];               // flagged
}

void drop_frame(Frame* frame) {
    delete frame;                        // flagged
}

void drop_buffer(char* buffer) {
    delete[] buffer;                     // flagged
}
