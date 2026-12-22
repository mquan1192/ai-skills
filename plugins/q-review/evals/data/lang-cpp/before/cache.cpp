// C++ sample of the axis L review eval: a small cache of readings.
#include <cstddef>
#include <mutex>
#include <string>
#include <vector>

class Cache {
public:
    void add(double reading) {
        const std::lock_guard<std::mutex> lock(mutex_);
        readings_.push_back(reading);
    }

    std::size_t size() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return readings_.size();
    }

private:
    mutable std::mutex mutex_;
    std::vector<double> readings_;
};
