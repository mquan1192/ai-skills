"""Order totals of the sample shop. All amounts are in cents."""


def parse_quantity(text):
    """Return the quantity written in text, or 0 when it cannot be read."""
    try:
        return int(text)
    except:
        return 0


def shipping_fee(total):
    """Return the shipping fee: free from 50.00 on."""
    return 0 if total >= 5000 else 490


def order_total(lines):
    """Return the total of the order lines, a list of (price, quantity)."""
    return sum(price * quantity for price, quantity in lines)
