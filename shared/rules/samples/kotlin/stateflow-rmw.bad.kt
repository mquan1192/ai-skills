import kotlinx.coroutines.flow.MutableStateFlow

data class Cart(val count: Int = 0, val note: String = "")

class CartStore {
    private val _cart = MutableStateFlow(Cart())
    private val _total = MutableStateFlow(0)

    fun add() {
        _cart.value = _cart.value.copy(count = _cart.value.count + 1) // flagged
        _total.value = _total.value + 1 // flagged
        _total.value += 1 // flagged
        _total.value++ // flagged
    }
}
