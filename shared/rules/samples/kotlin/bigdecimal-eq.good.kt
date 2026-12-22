import java.math.BigDecimal

// price == BigDecimal.ZERO in a comment is not code
const val HINT = "price == BigDecimal.ZERO"

fun isFree(price: BigDecimal): Boolean = price.compareTo(BigDecimal.ZERO) == 0

fun hasTax(rate: BigDecimal): Boolean = rate > BigDecimal.ZERO && rate <= BigDecimal("1")

fun isStart(total: BigDecimal): Boolean = total === BigDecimal.ZERO

fun sameText(price: BigDecimal): Boolean = price.toPlainString() == BigDecimal("1.50").toPlainString()

fun refund(price: BigDecimal, start: BigDecimal = BigDecimal.ZERO): BigDecimal = start - price
