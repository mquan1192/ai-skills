# ORD-21: percent discount on an order

1. `order_total` takes `discount`, a whole percentage from 0 to 50. Any other value raises `ValueError`.
2. The total stays a whole number of cents; half a cent is rounded up.
3. An order without lines costs 0.
4. A new file `labels.py` holds `format_total(total, currency)`, for example `12.05 EUR`.

Out of scope: the shipping fee.
