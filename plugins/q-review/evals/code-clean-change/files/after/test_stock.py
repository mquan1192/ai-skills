"""Tests of reserve."""
import unittest

from stock import OutOfStock, reserve


class ReserveTest(unittest.TestCase):
    """One test for each point of the ticket."""

    def test_returns_new_table(self):
        """The quantity is taken off in a new table; the old one stays."""
        stock = {"cup": 5, "bowl": 2}
        self.assertEqual(reserve(stock, "cup", 5), {"cup": 0, "bowl": 2})
        self.assertEqual(stock, {"cup": 5, "bowl": 2})

    def test_quantity_below_one(self):
        """Zero and negative quantities are refused."""
        for quantity in (0, -1):
            with self.assertRaises(ValueError):
                reserve({"cup": 5}, "cup", quantity)

    def test_unknown_sku(self):
        """A sku that is not in the table is refused."""
        with self.assertRaises(KeyError):
            reserve({"cup": 5}, "vase", 1)

    def test_more_than_on_hand(self):
        """One more than the stock on hand is refused."""
        with self.assertRaises(OutOfStock):
            reserve({"cup": 5}, "cup", 6)


if __name__ == "__main__":
    unittest.main()
