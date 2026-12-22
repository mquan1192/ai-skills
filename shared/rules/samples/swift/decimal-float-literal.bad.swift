import Foundation

struct PriceList {
    let unit: Decimal = 19.99 // goes through Double: flagged
    var fee: Decimal? = 3.133 // flagged
}

func total(_ count: Int) -> Decimal {
    let unit = Decimal(19.99) // flagged
    let refund = Decimal( -0.07) // flagged
    let limit = Decimal(14_757.75) // 14757.750000000002048: flagged
    return min(unit * Decimal(count) + refund, limit)
}
