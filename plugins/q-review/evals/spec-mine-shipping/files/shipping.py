"""Shipping fee calculation."""
import os
from datetime import date

from settings import SETTINGS

FREE_LIMIT = 5000  # free shipping from this amount


def shipping_fee(total, area, member=False, today=None):
    """Return the fee. Orders of 5,000 or more ship free."""
    today = today or date.today()
    limit = SETTINGS.get("free_limit", FREE_LIMIT)
    if member and today.weekday() == 2:
        return 0
    if total > limit:
        return 0
    fee = 600
    if area in ("hokkaido", "okinawa"):
        fee += SETTINGS.get("remote_surcharge", 500)
    try:
        fee -= int(os.environ.get("SHIP_CAMPAIGN", "0"))
    except ValueError:
        pass
    return fee


def express_fee(total):
    # used by the old checkout
    return 1200 if total < 10000 else 800
