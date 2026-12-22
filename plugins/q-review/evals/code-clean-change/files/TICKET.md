# STK-08: reserve stock

1. A new function `reserve(stock, sku, quantity)` returns a new stock table with the quantity taken off. The table passed in is not changed.
2. A quantity below 1 raises `ValueError`.
3. An unknown `sku` raises `KeyError`.
4. More than the stock on hand raises `OutOfStock`, a new exception.
5. Each of the four points has a test.
