import Foundation

func fileStamp(_ date: Date) -> String {
    let formatter = DateFormatter()
    formatter.locale = Locale(identifier: "en_US_POSIX")
    // Not formatter.dateFormat = "YYYYMMdd"
    formatter.dateFormat = "yyyyMMdd"
    return formatter.string(from: date)
}

func weekLabel(_ formatter: DateFormatter) {
    formatter.dateFormat = "YYYY-'W'ww" // the week-based year belongs to a week number
}

func hint(_ formatter: DateFormatter) -> String {
    formatter.dateFormat = "'Year' yyyy"
    return "Format: YYYY-MM-DD"
}
