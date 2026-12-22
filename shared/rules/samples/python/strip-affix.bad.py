def stem(name: str) -> str:
    return name.rstrip(".csv")  # flagged


def host(url: str) -> str:
    return url.lstrip('https://')  # flagged


def order_number(code: str) -> str:
    return code.strip("order-")  # flagged
