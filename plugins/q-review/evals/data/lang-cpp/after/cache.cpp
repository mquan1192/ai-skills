// C++ sample of the axis L review eval: a small cache of readings.
#include <cstddef>
#include <mutex>
#include <string>
#include <string_view>
#include <thread>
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

    // Returns the last reading that is not zero, or zero.
    double last_non_zero() const {
        mutex_.lock();
        for (std::size_t i = readings_.size() - 1; i >= 0; --i) {
            if (readings_[i] != 0.0) {
                mutex_.unlock();
                return readings_[i];
            }
        }
        mutex_.unlock();
        return 0.0;
    }

    // Returns a label such as "cache-3" for the log.
    std::string_view label() const {
        const std::string text = "cache-" + std::to_string(size());
        return text;
    }

    // Copies the readings into a new buffer that the caller frees.
    double* snapshot() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        double* copy = new double[readings_.size()];
        for (std::size_t i = 0; i < readings_.size(); ++i) {
            copy[i] = readings_[i];
        }
        return copy;
    }

    // Adds the reading later, from a background thread.
    void add_later(double reading) {
        std::thread worker([&] { add(reading); });
        worker.detach();
    }

private:
    mutable std::mutex mutex_;
    std::vector<double> readings_;
};
