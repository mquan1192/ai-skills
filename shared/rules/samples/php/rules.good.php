<?php

declare(strict_types=1);

namespace Shop\Good;

// PHP-CORE-01
/** @param list<string> $blocked */
function acceptCoupon(string $code, string $quantity, array $blocked): string
{
    if ($quantity === '') {
        return 'quantity missing';
    }

    return in_array($code, $blocked, true) ? 'blocked' : 'ok';
}

// PHP-CORE-02
function shipDay(string $text): string
{
    $time = strtotime($text);
    if ($time === false) {
        throw new \InvalidArgumentException('not a date');
    }

    return date('Y-m-d', $time);
}

function hasPrefix(string $sku): bool
{
    return strpos($sku, 'JP-') === 0;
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
    unset($price);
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
    return array_replace($names, $changes);
}

// PHP-CORE-05
/**
 * @param list<int> $stock
 * @return list<int>
 */
function inStock(array $stock): array
{
    return array_values(array_filter($stock, fn (int $n): bool => $n > 0));
}

// PHP-CORE-06
function nextBilling(\DateTimeImmutable $day): \DateTimeImmutable
{
    $next = $day->modify('first day of next month');
    $last = (int) $next->format('t');

    return $next->setDate(
        (int) $next->format('Y'),
        (int) $next->format('n'),
        min((int) $day->format('j'), $last),
    );
}

// PHP-CORE-07
function parseDue(string $text): ?\DateTimeImmutable
{
    $day = \DateTimeImmutable::createFromFormat('!Y-m-d', $text);

    $seen = \DateTimeImmutable::getLastErrors(); // false when there is nothing to report (PHP 8.2)
    $clean = $seen === false || $seen['warning_count'] + $seen['error_count'] === 0;

    return $day !== false && $clean ? $day : null;
}

// PHP-CORE-08
function businessDay(int $time): string
{
    // A time given as "@seconds" is always UTC, so the zone is set after it.
    $now = (new \DateTimeImmutable("@$time"))->setTimezone(new \DateTimeZone('Asia/Tokyo'));

    return $now->format('Y-m-d');
}

// PHP-CORE-09
function toCents(float $price): int
{
    return (int) round($price * 100);
}

// PHP-CORE-10
function shortName(string $name): string
{
    return grapheme_strlen($name) > 10 ? grapheme_substr($name, 0, 10) : $name;
}

// PHP-CORE-11
function readWindowsText(string $bytes): string
{
    return mb_convert_encoding($bytes, 'UTF-8', 'SJIS-win');
}

// PHP-CORE-12
/** @return list<string|null> */
function csvFields(string $line): array
{
    return str_getcsv($line, ',', '"', '');
}

// PHP-CORE-13
function readOrder(string $json): mixed
{
    return json_decode($json, true, flags: JSON_THROW_ON_ERROR);
}

// PHP-CORE-14
function moveStock(\PDO $db, callable $work): void
{
    $db->beginTransaction();
    try {
        $work($db);
        $db->commit();
    } catch (\Throwable $e) {
        $db->rollBack();
        throw $e;
    }
}

// PHP-SEC-01
/** @return array<mixed> */
function customerOrders(\PDO $db, string $name, string $sort): array
{
    $column = match ($sort) {
        'total' => 'total',
        default => 'id',
    };
    $st = $db->prepare("SELECT id FROM orders WHERE customer = ? ORDER BY $column");
    $st->execute([$name]);

    return $st->fetchAll(\PDO::FETCH_COLUMN);
}

// PHP-SEC-02
function noteHtml(string $note): string
{
    $text = htmlspecialchars($note, ENT_QUOTES, 'UTF-8');
    $json = json_encode(['note' => $note], JSON_HEX_TAG | JSON_THROW_ON_ERROR);

    return "<p title='$text'>note</p><script>const data = $json;</script>";
}

// PHP-SEC-03
function storePassword(string $password): string
{
    if (strlen($password) > 72) {
        throw new \LengthException('the password is longer than 72 bytes');
    }

    return password_hash($password, PASSWORD_BCRYPT);
}

// PHP-SEC-04
function resetToken(int $userId): string
{
    return $userId . '.' . bin2hex(random_bytes(32));
}

function tokenMatches(string $stored, string $given): bool
{
    return hash_equals($stored, $given);
}

// PHP-SEC-05
function readUpload(string $base, string $name): ?string
{
    $root = realpath($base);
    $path = realpath($base . '/' . $name);
    if ($root === false || $path === false || strpos($path, $root . DIRECTORY_SEPARATOR) !== 0) {
        return null;
    }

    return (string) file_get_contents($path);
}

// PHP-SEC-06
function readCart(string $data): mixed
{
    return unserialize($data, ['allowed_classes' => false]);
}

// PHP-SEC-07
function listFile(string $name): string
{
    $process = proc_open(['ls', '--', $name], [1 => ['pipe', 'w']], $pipes);
    if ($process === false) {
        throw new \RuntimeException('ls did not start');
    }
    $output = (string) stream_get_contents($pipes[1]);
    fclose($pipes[1]);
    proc_close($process);

    return $output;
}

// PHP-SEC-08
function secretPage(bool $signedIn): void
{
    if (!$signedIn) {
        header('Location: /login');
        exit;
    }
    echo 'invoice list';
}
