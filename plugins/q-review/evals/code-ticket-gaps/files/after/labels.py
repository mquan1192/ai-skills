"""Text for amounts of the sample shop."""


def format_total(total, currency):
    """Return an amount in cents as text, for example 12.05 EUR."""
    sign = "-" if total < 0 else ""
    whole, cents = divmod(abs(total), 100)
    return "%s%d.%02d %s" % (sign, whole, cents, currency)
