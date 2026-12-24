from shipping import shipping_fee


def checkout(cart, customer):
    total = sum(i["price"] * i["qty"] for i in cart)
    if not cart:
        return None
    fee = shipping_fee(total, customer.get("area", ""), customer.get("member", False))
    order = {"total": total, "fee": fee, "grand_total": total + fee, "status": "new"}
    if order["grand_total"] > 300000:
        order["status"] = "hold"
    return order
