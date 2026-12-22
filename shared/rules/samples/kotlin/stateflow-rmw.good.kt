import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update

data class Cart(val count: Int = 0, val note: String = "")

class CartStore {
    private val _cart = MutableStateFlow(Cart())
    private val _last = MutableStateFlow(Cart())
    private val hint = "_cart.value = _cart.value.copy()"

    // not _cart.value = _cart.value.copy(count = 1)
    fun add() {
        _cart.update { it.copy(count = it.count + 1) }
    }

    fun reset() {
        _last.value = _cart.value
        _cart.value = Cart()
    }

    fun isEmpty(): Boolean = _cart.value == _last.value
}
