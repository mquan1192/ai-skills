Checked with Kotlin 2.5.0, kotlinx.coroutines 1.11.0, detekt 1.23.8 and JDK 21 on Linux, 2026-12-22.

# Kotlin: ten faults with Bad / Good pairs

A code such as `KT-CORO-01` names a rule of the pack: `q code rules kotlin --code KT-CORO-01` prints it. "Found by" names the lint rule that reports the fault; `read` means that only a reader finds it. A project rule wins over this file. The compiler accepts every fault here.

## Contents

1 swallowed cancel · 2 lost timeout · 3 scope that dies · 4 `async` in the wrong scope · 5 clean-up that is skipped · 6 lost update of a `StateFlow` · 7 `collect` that never returns · 8 `/` of `BigDecimal` · 9 `?.let` with `?: run` · 10 rows lost in `associate`

## Pairs

### 1. `KT-CORO-01`: `runCatching` around a suspend call swallows the cancel

```kotlin
// Bad: after a cancel the caller runs on, as if nothing was found
suspend fun loadOrNull(load: suspend () -> String): String? =
    runCatching { load() }.getOrNull()
```

```kotlin
// Good: a cancel of this coroutine goes up; a timeout inside load gives null
import kotlinx.coroutines.*

suspend fun loadOrNull(load: suspend () -> String): String? =
    try {
        load()
    } catch (e: CancellationException) {
        currentCoroutineContext().ensureActive()
        null
    } catch (e: Exception) {
        null
    }
```

`catch (e: Exception)` alone has the same fault, and so has `IllegalStateException`. A plain `throw e` there also sends a timeout of `load` up as a cancel (pair 2). Found by: detekt `SuspendFunSwallowedCancellation` (off by default, needs types, sees only `runCatching`) or read.

### 2. `KT-CORO-02`: a timeout that leaves the coroutine is lost as a normal cancel

```kotlin
// Bad: no report, no error, no log line when the load is too slow
import kotlinx.coroutines.*

fun CoroutineScope.refresh(load: suspend () -> Unit, report: (String) -> Unit) = launch {
    withTimeout(50) { load() }
    report("done")
}
```

```kotlin
// Good: the timeout is handled where it is set
import kotlinx.coroutines.*

fun CoroutineScope.refresh(load: suspend () -> Unit, report: (String) -> Unit) = launch {
    val done = withTimeoutOrNull(50) { load(); true }
    report(if (done == null) "timeout" else "done")
}
```

Found by: read.

### 3. `KT-CORO-04`: one failed child ends a scope that has a plain `Job`

```kotlin
// Bad: after the first failed send, every later send does nothing
import kotlinx.coroutines.*

class Notifier(onError: CoroutineExceptionHandler) {
    private val scope = CoroutineScope(Dispatchers.Default + onError)
    fun send(message: suspend () -> Unit) = scope.launch { message() }
    fun close() = scope.cancel()
}
```

```kotlin
// Good
import kotlinx.coroutines.*

class Notifier(onError: CoroutineExceptionHandler) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default + onError)
    fun send(message: suspend () -> Unit) = scope.launch { message() }
    fun close() = scope.cancel()
}
```

`CoroutineScope(...)` adds a plain `Job` when none is given. Found by: read.

### 4. `KT-CORO-05`: `try` around `await` does not save a `coroutineScope`

```kotlin
// Bad: the caught error of stock() still cancels price() and fails the whole call
import java.io.IOException
import kotlinx.coroutines.*

suspend fun page(price: suspend () -> Int, stock: suspend () -> Int): Pair<Int, Int?> =
    coroutineScope {
        val p = async { price() }
        val s = async { stock() }
        val left = try { s.await() } catch (e: IOException) { null }
        p.await() to left
    }
```

```kotlin
// Good: one part may fail alone
import java.io.IOException
import kotlinx.coroutines.*

suspend fun page(price: suspend () -> Int, stock: suspend () -> Int): Pair<Int, Int?> =
    supervisorScope {
        val p = async { price() }
        val s = async { stock() }
        val left = try { s.await() } catch (e: IOException) { null }
        p.await() to left
    }
```

In a `supervisorScope`, an `async` that nobody awaits fails in silence. Found by: read.

### 5. `KT-CORO-10`: after a cancel, a suspend call in `finally` is cut off

```kotlin
// Bad: a cancelled job never gives the ticket back
suspend fun <T> withTicket(release: suspend () -> Unit, work: suspend () -> T): T =
    try {
        work()
    } finally {
        release()
    }
```

```kotlin
// Good
import kotlinx.coroutines.*

suspend fun <T> withTicket(release: suspend () -> Unit, work: suspend () -> T): T =
    try {
        work()
    } finally {
        withContext(NonCancellable) { release() }
    }
```

`release` starts, but its first suspension point throws. Do not pass `NonCancellable` to `launch`: the job then ignores the cancel of its scope. Found by: read.

### 6. `KT-CORO-09`: a read and then a write of `value` loses updates

```kotlin
// Bad: two threads read the same list, and one item is lost
import kotlinx.coroutines.flow.*

class Cart {
    private val _items = MutableStateFlow(emptyList<String>())
    val items: StateFlow<List<String>> = _items.asStateFlow()
    fun add(item: String) { _items.value = _items.value + item }
}
```

```kotlin
// Good
import kotlinx.coroutines.flow.*

class Cart {
    private val _items = MutableStateFlow(emptyList<String>())
    val items: StateFlow<List<String>> = _items.asStateFlow()
    fun add(item: String) { _items.update { it + item } }
}
```

A `MutableList` that is changed in place and set again is equal to itself, so nothing is sent. Found by: read; `q code lang-scan` lists the place.

### 7. `KT-CORO-11`: `collect` on a `StateFlow` never returns

```kotlin
// Bad: the stock is never shown
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*

fun CoroutineScope.watch(price: StateFlow<Int>, stock: StateFlow<Int>, show: (String) -> Unit) =
    launch {
        price.collect { show("price $it") }
        stock.collect { show("stock $it") }
    }
```

```kotlin
// Good: one launch for each flow
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*

fun CoroutineScope.watch(price: StateFlow<Int>, stock: StateFlow<Int>, show: (String) -> Unit) =
    launch {
        launch { price.collect { show("price $it") } }
        launch { stock.collect { show("stock $it") } }
    }
```

Found by: kotlinc `UNREACHABLE_CODE`, only with `-Wextra` and a static type of `StateFlow` or `SharedFlow`.

### 8. `KT-CORE-02`: `/` on `BigDecimal` keeps the scale of the left value

```kotlin
// Bad: 10 / 4 gives 2, because the result has no decimals
import java.math.BigDecimal

fun unitPrice(total: BigDecimal, count: BigDecimal): BigDecimal = total / count
```

```kotlin
// Good: 2.50
import java.math.BigDecimal
import java.math.RoundingMode

fun unitPrice(total: BigDecimal, count: BigDecimal): BigDecimal =
    total.divide(count, 2, RoundingMode.HALF_UP)
```

`==` also looks at the scale: `BigDecimal("0.00") == BigDecimal.ZERO` is false, so use `compareTo`. Found by: read.

### 9. `KT-CORE-05`: `?.let { } ?: run { }` can run both blocks

```kotlin
// Bad: put() returns null for a new item, so the second block runs too
fun reserve(item: String?, stock: MutableMap<String, Int>, log: MutableList<String>) {
    item?.let { stock.put(it, 1) } ?: run { log += "no item" }
}
```

```kotlin
// Good
fun reserve(item: String?, stock: MutableMap<String, Int>, log: MutableList<String>) {
    if (item != null) stock.put(item, 1) else log += "no item"
}
```

Found by: read.

### 10. `KT-CORE-04`: `associate` keeps only the last row of a key

```kotlin
// Bad: two lines of order A, and the count of the first one is gone
class Line(val order: String, val count: Int)

fun countByOrder(lines: List<Line>): Map<String, Int> =
    lines.associate { it.order to it.count }
```

```kotlin
// Good
class Line(val order: String, val count: Int)

fun countByOrder(lines: List<Line>): Map<String, Int> =
    lines.groupBy { it.order }.mapValues { (_, same) -> same.sumOf { it.count } }
```

`associateBy` and `toMap` do the same. Found by: read.
