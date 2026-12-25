from shipping import shipping_fee


def test_free_at_limit():
    assert shipping_fee(5000, "tokyo") == 600


def test_remote():
    assert shipping_fee(1000, "okinawa") == 1100
