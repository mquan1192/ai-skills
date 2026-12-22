import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class StockSync(private val scope: CoroutineScope) {
    fun start() {
        CoroutineScope(Dispatchers.IO).launch { send() } // flagged
        CoroutineScope(Dispatchers.Default + SupervisorJob()).async { send() } // flagged
        scope.launch(Job()) { send() } // flagged
        scope.async(Dispatchers.IO + SupervisorJob()) { send() } // flagged
    }

    suspend fun flush() = withContext(SupervisorJob()) { send() } // flagged

    private fun send() = Unit
}
