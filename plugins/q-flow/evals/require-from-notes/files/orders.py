"""Orders of the shop. Storage: SQLite, table orders(id, customer_id, total, status, created_at, note)."""
import sqlite3


def list_orders(db: sqlite3.Connection, customer_id: int):
    return db.execute("SELECT id, total, status, created_at FROM orders WHERE customer_id=?", (customer_id,)).fetchall()
