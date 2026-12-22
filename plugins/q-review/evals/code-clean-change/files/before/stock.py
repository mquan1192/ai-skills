"""Stock table of the sample shop: a dict from sku to the number on hand."""


def add_delivery(stock, sku, quantity):
    """Add a delivery to the stock table."""
    try:
        stock[sku] += quantity
    except:
        stock[sku] = quantity
    return stock
