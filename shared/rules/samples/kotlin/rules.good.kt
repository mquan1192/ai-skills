@file:JvmName("Rules")

package sample

import java.io.File
import java.io.IOException
import java.io.InputStreamReader
import java.math.BigDecimal
import java.math.RoundingMode
import java.nio.charset.Charset
import java.nio.file.Path
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.ResolverStyle
import java.util.Locale
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.cancel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.supervisorScope
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

// KT-CORE-01
fun region(): String? = System.getProperty("order.region")

fun regionLength(): Int = region()?.length ?: 0

// KT-CORE-02
fun unitPrice(total: BigDecimal, count: BigDecimal): BigDecimal =
    total.divide(count, 2, RoundingMode.HALF_UP)

fun isPaid(rest: BigDecimal): Boolean = rest.compareTo(BigDecimal.ZERO) == 0

// KT-CORE-03
fun cells(line: String): List<String> = line.split("|")

fun digits(phone: String): String = phone.replace(Regex("[^0-9]"), "")

// KT-CORE-04
data class OrderLine(val orderId: String, val count: Int)

fun countByOrder(lines: List<OrderLine>): Map<String, Int> =
    lines.groupBy { it.orderId }.mapValues { (_, same) -> same.sumOf { it.count } }

// KT-CORE-05
fun reserve(item: String?, stock: MutableMap<String, Int>, log: MutableList<String>) {
    if (item != null) {
        stock.put(item, 1)
    } else {
        log += "no item"
    }
}

// KT-CORE-06
interface Db {
    fun query(sql: String, vararg args: Any?): List<String>
}

fun findOrders(db: Db, code: String): List<String> =
    db.query("SELECT id FROM orders WHERE code = ?", code)

// KT-CORE-07
fun openCodes(file: File): List<String> =
    file.useLines { lines -> lines.filter { it.startsWith("open") }.toList() }

// KT-CORE-08
fun readItem(file: File): String {
    val strict = Charset.forName("windows-31j").newDecoder()
    return InputStreamReader(file.inputStream(), strict).use { it.readText() }
}

// KT-CORE-09
fun csvAmount(amount: Double): String = "%.2f".format(Locale.ROOT, amount)

fun csvRate(rate: Double): String = String.format(Locale.ROOT, "%.2f", rate)

// KT-CORE-10
fun stamp(day: LocalDate): String = DateTimeFormatter.ofPattern("yyyy-MM-dd").format(day)

private val typed = DateTimeFormatter.ofPattern("uuuu/MM/dd").withResolverStyle(ResolverStyle.STRICT)

fun dueDate(text: String): LocalDate = LocalDate.parse(text, typed) // error for 2026/02/31

// KT-CORE-11
private val shopZone = ZoneId.of("Asia/Tokyo")

fun businessDay(): LocalDate = LocalDate.now(shopZone)

// KT-CORE-12
fun dueDates(first: LocalDate, months: Int): List<LocalDate> =
    List(months) { first.plusMonths(it.toLong()) }

// KT-CORE-13
fun shorten(title: String, max: Int): String {
    val text = java.text.Normalizer.normalize(title, java.text.Normalizer.Form.NFC)
    return if (text.codePointCount(0, text.length) <= max) text
    else text.substring(0, text.offsetByCodePoints(0, max))
}

fun fitsColumn(title: String, maxBytes: Int): Boolean = title.toByteArray().size <= maxBytes

// KT-CORE-14
fun target(folder: Path, name: String): Path {
    val base = folder.toAbsolutePath().normalize()
    val file = base.resolve(name).normalize()
    if (!file.startsWith(base)) {
        throw IOException("outside the folder")
    }
    return file
}

// KT-CORO-01
suspend fun loadOrNull(load: suspend () -> String): String? =
    try {
        load()
    } catch (e: IOException) {
        println("load failed: $e")
        null
    }

suspend fun loadOrEmpty(load: suspend () -> String): String =
    try {
        load()
    } catch (e: Exception) {
        currentCoroutineContext().ensureActive() // a timeout inside `load` is a failure, not a cancel of this coroutine
        println("load failed: $e")
        ""
    }

// KT-CORO-02
suspend fun refresh(load: suspend () -> Unit, report: (String) -> Unit): Unit = coroutineScope {
    launch {
        val done = withTimeoutOrNull(50) { load(); true }
        report(if (done == null) "timeout" else "done")
    }
}

// KT-CORO-03
class StockSync(private val scope: CoroutineScope) {
    fun startAll(send: suspend () -> Unit) {
        scope.launch { send() }
        scope.launch(Dispatchers.Default) { send() }
    }
}

// KT-CORO-04
class Notifier(onError: CoroutineExceptionHandler) : AutoCloseable {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default + onError)

    fun send(message: suspend () -> Unit): Job = scope.launch { message() }

    override fun close() = scope.cancel()
}

// KT-CORO-05
suspend fun priceAndStock(price: suspend () -> Int, stock: suspend () -> Int): Pair<Int, Int?> =
    supervisorScope {
        val p = async { price() }
        val s = async { stock() }
        val left = try { s.await() } catch (e: IOException) { null }
        p.await() to left
    }

// KT-CORO-06
class PriceBook(private val worker: CoroutineDispatcher) {
    private suspend fun read(item: String): Int = withContext(worker) { item.length }

    suspend fun price(item: String): Int = withContext(worker) { read(item) }
}

// KT-CORO-07
suspend fun countAll(parts: List<Int>): Int = withContext(Dispatchers.Default) {
    parts.map { async { it } }.awaitAll().sum()
}

// KT-CORO-08
class Shelf {
    private val mutex = Mutex()
    private var count = 0

    suspend fun add(n: Int): Int = mutex.withLock { addLocked(n) }

    suspend fun addTwice(n: Int): Int = mutex.withLock { addLocked(n); addLocked(n) }

    private fun addLocked(n: Int): Int { count += n; return count }
}

// KT-CORO-09
class Cart {
    private val _items = MutableStateFlow(emptyList<String>())
    val items: StateFlow<List<String>> = _items.asStateFlow()

    fun add(item: String) {
        _items.update { it + item }
    }
}

// KT-CORO-10
suspend fun <T> withTicket(release: suspend () -> Unit, work: suspend () -> T): T =
    try {
        work()
    } finally {
        withContext(NonCancellable) { release() }
    }

// KT-CORO-11
fun CoroutineScope.watch(price: StateFlow<Int>, stock: StateFlow<Int>, show: (String) -> Unit): Job =
    launch {
        launch { price.collect { show("price $it") } }
        launch { stock.collect { show("stock $it") } }
    }
