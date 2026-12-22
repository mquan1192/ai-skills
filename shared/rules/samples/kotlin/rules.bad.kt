@file:JvmName("Rules")

package sample

import java.io.File
import java.io.IOException
import java.math.BigDecimal
import java.nio.file.Path
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.GlobalScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

// KT-CORE-01
fun region() = System.getProperty("order.region")

fun regionLength(): Int = region().length

// KT-CORE-02
fun unitPrice(total: BigDecimal, count: BigDecimal): BigDecimal = total / count

fun isPaid(rest: BigDecimal): Boolean = rest == BigDecimal.ZERO

// KT-CORE-03
fun cells(line: String): List<String> = line.split("\\|")

fun digits(phone: String): String = phone.replace("[^0-9]", "")

// KT-CORE-04
data class OrderLine(val orderId: String, val count: Int)

fun countByOrder(lines: List<OrderLine>): Map<String, Int> =
    lines.associate { it.orderId to it.count }

// KT-CORE-05
fun reserve(item: String?, stock: MutableMap<String, Int>, log: MutableList<String>) {
    item?.let { stock.put(it, 1) } ?: run { log += "no item" }
}

// KT-CORE-06
interface Db {
    fun query(sql: String, vararg args: Any?): List<String>
}

fun findOrders(db: Db, code: String): List<String> =
    db.query("SELECT id FROM orders WHERE code = '$code'")

// KT-CORE-07
fun openCodes(file: File): Sequence<String> =
    file.useLines { lines -> lines.filter { it.startsWith("open") } }

// KT-CORE-08
fun readItem(file: File): String = file.readText()

// KT-CORE-09
fun csvAmount(amount: Double): String = "%.2f".format(amount)

fun csvRate(rate: Double): String = String.format("%.2f", rate)

// KT-CORE-10
fun stamp(day: LocalDate): String = DateTimeFormatter.ofPattern("YYYY-MM-dd").format(day)

private val typed = DateTimeFormatter.ofPattern("yyyy/MM/dd")

fun dueDate(text: String): LocalDate = LocalDate.parse(text, typed) // 2026/02/31 becomes 28 February

// KT-CORE-11
fun businessDay(): LocalDate = LocalDate.now() // still yesterday at 8:00 in Tokyo on a UTC server

// KT-CORE-12
fun dueDates(first: LocalDate, months: Int): List<LocalDate> =
    generateSequence(first) { it.plusMonths(1) }.take(months).toList() // 31 January, 28 February, 28 March

// KT-CORE-13
fun shorten(title: String, max: Int): String = title.take(max) // can cut a character in half

fun fitsColumn(title: String, maxBytes: Int): Boolean = title.length <= maxBytes

// KT-CORE-14
fun target(folder: Path, name: String): Path {
    val file = folder.resolve(name).normalize()
    if (!file.toString().startsWith(folder.toString())) { // passes for "../orders-old/x"
        throw IOException("outside the folder")
    }
    return file
}

// KT-CORO-01
suspend fun loadOrNull(load: suspend () -> String): String? =
    runCatching { load() }.getOrNull()

suspend fun loadOrEmpty(load: suspend () -> String): String =
    try {
        load()
    } catch (e: Exception) {
        println("load failed: $e")
        ""
    }

// KT-CORO-02
suspend fun refresh(load: suspend () -> Unit, report: (String) -> Unit): Unit = coroutineScope {
    launch {
        withTimeout(50) { load() }
        report("done")
    }
}

// KT-CORO-03
class StockSync(private val scope: CoroutineScope) {
    fun startAll(send: suspend () -> Unit) {
        GlobalScope.launch { send() }
        CoroutineScope(Dispatchers.Default).launch { send() }
        scope.launch(Job()) { send() }
    }
}

// KT-CORO-04
class Notifier(onError: CoroutineExceptionHandler) : AutoCloseable {
    private val scope = CoroutineScope(Dispatchers.Default + onError)

    fun send(message: suspend () -> Unit): Job = scope.launch { message() }

    override fun close() = scope.cancel()
}

// KT-CORO-05
suspend fun priceAndStock(price: suspend () -> Int, stock: suspend () -> Int): Pair<Int, Int?> =
    coroutineScope {
        val p = async { price() }
        val s = async { stock() }
        val left = try { s.await() } catch (e: IOException) { null }
        p.await() to left
    }

// KT-CORO-06
class PriceBook(private val worker: CoroutineDispatcher) {
    private fun read(item: String): Int = runBlocking { withContext(worker) { item.length } }

    suspend fun price(item: String): Int = withContext(worker) { read(item) }
}

// KT-CORO-07
suspend fun countAll(parts: List<Int>): Int {
    var total = 0
    withContext(Dispatchers.Default) {
        parts.forEach { launch { total += it } }
    }
    return total
}

// KT-CORO-08
class Shelf {
    private val mutex = Mutex()
    private var count = 0

    suspend fun add(n: Int): Int = mutex.withLock { count += n; count }

    suspend fun addTwice(n: Int): Int = mutex.withLock { add(n); add(n) }
}

// KT-CORO-09
class Cart {
    private val _items = MutableStateFlow(emptyList<String>())
    val items: StateFlow<List<String>> = _items.asStateFlow()

    fun add(item: String) {
        _items.value = _items.value + item
    }
}

// KT-CORO-10
suspend fun <T> withTicket(release: suspend () -> Unit, work: suspend () -> T): T =
    try {
        work()
    } finally {
        release()
    }

// KT-CORO-11
fun CoroutineScope.watch(price: StateFlow<Int>, stock: StateFlow<Int>, show: (String) -> Unit): Job =
    launch {
        price.collect { show("price $it") }
        stock.collect { show("stock $it") }
    }
