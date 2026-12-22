import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

const val HINT = "CoroutineScope(Dispatchers.IO).launch"

class StockSync : AutoCloseable {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    // not CoroutineScope(Dispatchers.IO).launch { send() }, nor launch(Job()) { }
    fun start() {
        scope.launch(Dispatchers.Default) { send() }
    }

    suspend fun follow() {
        CoroutineScope(currentCoroutineContext()).launch { send() }
        withContext(NonCancellable) { send() }
    }

    override fun close() = scope.cancel()

    private fun send() = Unit
}

val job = CoroutineScope(Dispatchers.Default).launch { } // kept by its owner
