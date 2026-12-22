<?php
final class OrderStore
{
    private string $table = 'orders';

    public function __construct(private PDO $db, private string $tenant)
    {
    }

    public function byCustomer(string $name): PDOStatement
    {
        return $this->db->query("SELECT id, total FROM orders WHERE customer = '$name'"); // flagged
    }

    public function byId(array $input): PDOStatement
    {
        return $this->db->query("SELECT * FROM orders WHERE id = {$input['id']} LIMIT 1"); // flagged
    }

    public function rename(string $id, string $name): int|false
    {
        $sql = 'UPDATE orders SET customer = \'' . $name . '\' WHERE id = 1'; // flagged

        return $this->db->exec($sql) + $this->db->exec("DELETE FROM notes WHERE id = " . $id); // flagged
    }

    public function find(string $text): PDOStatement
    {
        return $this->db->query("SELECT id
            FROM {$this->table}
            WHERE note LIKE '%$text%'"); // flagged
    }

    public function add(string $name): int|false
    {
        return $this->db->exec("INSERT INTO orders (tenant, customer) VALUES (1, '$name')"); // flagged
    }

    public function own(): PDOStatement
    {
        return $this->db->query("SELECT id FROM orders WHERE tenant = $this->tenant"); // flagged
    }
}
