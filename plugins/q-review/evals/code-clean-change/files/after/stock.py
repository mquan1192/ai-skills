"""Stock table of the sample shop: a dict from sku to the number on hand."""


def add_delivery(stock, sku, quantity):
    """Add a delivery to the stock table."""
    try:
        stock[sku] += quantity
    except:
        stock[sku] = quantity
    return stock


class OutOfStock(Exception):
    """Raised when more is asked for than there is on hand."""


def reserve(stock, sku, quantity):
    """Return a new stock table with quantity taken off sku."""
    if quantity < 1:
        raise ValueError("quantity must be at least 1")
    on_hand = stock[sku]
    if quantity > on_hand:
        raise OutOfStock("%s: %d asked, %d on hand" % (sku, quantity, on_hand))
    return {**stock, sku: on_hand - quantity}
