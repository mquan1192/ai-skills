import Foundation

struct PriceList {
    let unit: Decimal = Decimal(1999) / 100
    let half: Decimal = 0.5 // a Double holds one half without any loss
    let ratio: Double = 19.99
    let count: Decimal = 20
    let fee: Decimal = 1_000.5
}

// Not Decimal(19.99): the literal is a Double first.
func total(_ count: Int, unit text: String) -> Decimal? {
    let hint = "do not write Decimal(19.99)"
    print(hint, Decimal(count), Decimal(2.25))
    return Decimal(string: "19.99").map { $0 * Decimal(count) }
}
