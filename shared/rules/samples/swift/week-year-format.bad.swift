import Foundation

func fileStamp(_ date: Date) -> String {
    let formatter = DateFormatter()
    formatter.locale = Locale(identifier: "en_US_POSIX")
    formatter.dateFormat = "YYYYMMdd" // flagged
    return formatter.string(from: date)
}

func shortDay(_ formatter: DateFormatter) {
    formatter.dateFormat = "dd/MM/YY" // flagged
}
