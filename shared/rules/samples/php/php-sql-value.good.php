<?php
final class OrderStore
{
    private string $table = 'orders';

    public function __construct(private PDO $db)
    {
    }

    // "SELECT id FROM orders WHERE customer = '$name'" in a comment is not a finding.
    public function byCustomer(string $name): array
    {
        $st = $this->db->prepare("SELECT id, total FROM {$this->table} WHERE customer = :name");
        $st->execute(['name' => $name]);

        return $st->fetchAll();
    }

    public function byIds(array $ids): array
    {
        $marks = implode(',', array_fill(0, count($ids), '?'));
        $st = $this->db->prepare("SELECT id FROM orders WHERE id IN ($marks) AND open = 1");
        $st->execute(array_values($ids));

        return $st->fetchAll();
    }

    public function joined(bool $archived): PDOStatement
    {
        $alias = $archived ? 'old' : 'i';
        $sql = "SELECT o.id FROM orders o JOIN items $alias ON o.id = $alias.order_id";
        $sql .= ' WHERE o.open = 1';

        return $this->db->query($sql);
    }

    public function sorted(string $wanted): PDOStatement
    {
        $column = $wanted === 'total' ? 'total' : 'id';

        return $this->db->query("SELECT id FROM orders ORDER BY $column DESC");
    }

    public function quoted(string $name): PDOStatement
    {
        return $this->db->query('SELECT id FROM orders WHERE customer = ' . $this->db->quote($name));
    }

    public function label(string $name): string
    {
        return "Select a name from the list, for example '" . strtoupper($name) . "', or type the total: $name";
    }
}

function numbered(PgSql\Connection $db, int $id): PgSql\Result|false
{
    return pg_query_params($db, 'SELECT id FROM orders WHERE id = $1', [$id]);
}
