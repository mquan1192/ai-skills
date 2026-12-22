import java.math.BigDecimal

fun isFree(price: BigDecimal): Boolean = price == BigDecimal.ZERO // flagged

fun hasTax(rate: BigDecimal): Boolean {
    if (rate != BigDecimal("0")) { // flagged
        return true
    }
    return BigDecimal.ZERO != rate // flagged
}

fun isFull(share: BigDecimal): Boolean =
    share == BigDecimal(1) // flagged
