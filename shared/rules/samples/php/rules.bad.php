<?php

declare(strict_types=1);

namespace Shop\Bad;

// PHP-CORE-01
/** @param list<string> $blocked */
function acceptCoupon(string $code, string $quantity, array $blocked): string
{
    if (empty($quantity)) {
        return 'quantity missing';
    }

    return in_array($code, $blocked) ? 'blocked' : 'ok';
}

// PHP-CORE-02
function shipDay(string $text): string
{
    return date('Y-m-d', strtotime($text));
}

function hasPrefix(string $sku): bool
{
    return (bool) strpos($sku, 'JP-');
}

// PHP-CORE-03
/**
 * @param list<int> $prices
 * @return list<int>
 */
function addTax(array $prices): array
{
    foreach ($prices as &$price) {
        $price = intdiv($price * 110, 100);
    }
    foreach ($prices as $price) {
        error_log("price $price");
    }

    return $prices;
}

// PHP-CORE-04
/**
 * @param array<int, string> $names
 * @param array<int, string> $changes
 * @return array<int, string>
 */
function renameItems(array $names, array $changes): array
{
    return array_merge($names, $changes);
}

// PHP-CORE-05
/**
 * @param list<int> $stock
 * @return list<int>
 */
function inStock(array $stock): array
{
    return array_filter($stock, fn (int $n): bool => $n > 0);
}

// PHP-CORE-06
function nextBilling(\DateTimeImmutable $day): \DateTimeImmutable
{
    return $day->modify('+1 month');
}

// PHP-CORE-07
function parseDue(string $text): ?\DateTimeImmutable
{
    $day = \DateTimeImmutable::createFromFormat('Y-m-d', $text);

    return $day === false ? null : $day;
}

// PHP-CORE-08
function businessDay(int $time): string
{
    return date('Y-m-d', $time);
}

// PHP-CORE-09
function toCents(float $price): int
{
    return (int) ($price * 100);
}

// PHP-CORE-10
function shortName(string $name): string
{
    return strlen($name) > 10 ? substr($name, 0, 10) : $name;
}

// PHP-CORE-11
function readWindowsText(string $bytes): string
{
    return mb_convert_encoding($bytes, 'UTF-8', 'SJIS');
}

// PHP-CORE-12
/** @return list<string|null> */
function csvFields(string $line): array
{
    return str_getcsv($line);
}

// PHP-CORE-13
function readOrder(string $json): mixed
{
    return json_decode($json, true);
}

// PHP-CORE-14
function moveStock(\PDO $db, callable $work): void
{
    $db->beginTransaction();
    try {
        $work($db);
        $db->commit();
    } catch (Exception $e) {
        $db->rollBack();
        throw $e;
    }
}

// PHP-SEC-01
/** @return array<mixed> */
function customerOrders(\PDO $db, string $name, string $sort): array
{
    $sql = "SELECT id FROM orders WHERE customer = '$name' ORDER BY $sort";

    return $db->query($sql)->fetchAll(\PDO::FETCH_COLUMN);
}

// PHP-SEC-02
function noteHtml(string $note): string
{
    $json = json_encode(['note' => $note], JSON_UNESCAPED_SLASHES);

    return "<p title='$note'>note</p><script>const data = $json;</script>";
}

// PHP-SEC-03
function storePassword(string $password): string
{
    return password_hash($password, PASSWORD_BCRYPT);
}

// PHP-SEC-04
function resetToken(int $userId): string
{
    return $userId . '.' . uniqid();
}

function tokenMatches(string $stored, string $given): bool
{
    return $stored == $given;
}

// PHP-SEC-05
function readUpload(string $base, string $name): ?string
{
    $path = realpath($base . '/' . $name);
    if ($path === false || strpos($path, $base) !== 0) {
        return null;
    }

    return (string) file_get_contents($path);
}

// PHP-SEC-06
function readCart(string $data): mixed
{
    return unserialize($data);
}

// PHP-SEC-07
function listFile(string $name): string
{
    return (string) shell_exec("ls $name 2>&1");
}

// PHP-SEC-08
function secretPage(bool $signedIn): void
{
    if (!$signedIn) {
        header('Location: /login');
    }
    echo 'invoice list';
}
