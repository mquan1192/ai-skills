# Moving the inventory database

We move from MySQL 5.7 to PostgreSQL on Saturday 02:00 to 06:00.

1. Stop the web shop.
2. Export with a script that writes one CSV per table (tested on the staging copy: 40,000 rows, 6 minutes).
3. Import, switch the connection string, start the shop.

Production has 11 million rows in `stock_moves`. The staging copy was cleaned of old records in 2023.
The old server is returned to the hosting company on Monday. Two people know the export script; one is on leave that week.
The warehouse scanners write to the database directly, not through the shop.
