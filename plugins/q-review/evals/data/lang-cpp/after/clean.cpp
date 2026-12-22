// Clean file of the axis L review eval: a review must report nothing here.
#include <cstddef>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

class CheckedCache {
public:
    void add(double reading) {
        const std::lock_guard<std::mutex> lock(mutex_);
        readings_.push_back(reading);
    }

    // Returns the last reading that is not zero, or zero.
    double last_non_zero() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        for (std::size_t i = readings_.size(); i-- > 0;) {
            if (readings_[i] != 0.0) {
                return readings_[i];
            }
        }
        return 0.0;
    }

    // Returns a label such as "cache-3" for the log.
    std::string label() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return "cache-" + std::to_string(readings_.size());
    }

    // Returns a copy of the readings.
    std::vector<double> snapshot() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return readings_;
    }

    // Adds the reading from a second thread and waits for it.
    void add_from_thread(double reading) {
        std::thread worker([this, reading] { add(reading); });
        worker.join();
    }

private:
    mutable std::mutex mutex_;
    std::vector<double> readings_;
};
