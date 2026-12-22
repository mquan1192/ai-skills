Checked with PHP 8.3.6 and PHPStan 2.4.1 on Linux, 2026-12-22.

# PHP: ten faults with Bad / Good pairs

A code such as `PHP-CORE-12` names a rule of the pack: `q code rules php --code PHP-CORE-12` prints it. "Found by" names the check that reports the fault: a PHPStan rule, or a pattern of `q code lang-scan`; `read` means that only a reader finds it. A project rule wins over this file.

## Contents

1 loose comparison · 2 broken JSON · 3 `foreach` by reference · 4 gaps in a list · 5 one month later · 6 parsing a date · 7 cutting text · 8 CSV escape · 9 rollback that never runs · 10 shell

## Pairs

### 1. `PHP-CORE-01`: `==`, `empty` and a loose `in_array` call different texts equal

```php
<?php // Bad: "1e1" matches the blocked code "10", and the quantity "0" counts as missing
function check(string $code, string $quantity, array $blocked): string
{
    if (empty($quantity)) {
        return 'quantity missing';
    }
    return in_array($code, $blocked) ? 'blocked' : 'ok';
}
```

```php
<?php // Good
function check(string $code, string $quantity, array $blocked): string
{
    if ($quantity === '') {
        return 'quantity missing';
    }
    return in_array($code, $blocked, true) ? 'blocked' : 'ok';
}
```

Found by: read.

### 2. `PHP-CORE-13`: `json_decode` gives `null` for broken input and says nothing

```php
<?php // Bad: half a message gives the total 0
function orderTotal(string $json): int
{
    $order = json_decode($json, true);
    return $order['total'] ?? 0;
}
```

```php
<?php // Good: broken input throws JsonException
function orderTotal(string $json): int
{
    $order = json_decode($json, true, flags: JSON_THROW_ON_ERROR);
    return $order['total'] ?? 0;
}
```

`json_encode` returns `false` for text that is not UTF-8; the same flag makes it throw. Found by: read.

### 3. `PHP-CORE-03`: after `foreach` by reference, the variable still points to the last element

```php
<?php // Bad: [100, 200, 300] gives [110, 220, 220]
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
```

```php
<?php // Good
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
```

Found by: `q code lang-scan` (`php-foreach-ref-reuse`).

### 4. `PHP-CORE-05`: `array_filter` and `array_unique` keep the old keys

```php
<?php // Bad: [0, 5, 7] becomes the JSON object {"1":5,"2":7}
/**
 * @param list<int> $stock
 * @return list<int>
 */
function inStock(array $stock): array
{
    return array_filter($stock, fn (int $n): bool => $n > 0);
}
```

```php
<?php // Good: [5,7]
/**
 * @param list<int> $stock
 * @return list<int>
 */
function inStock(array $stock): array
{
    return array_values(array_filter($stock, fn (int $n): bool => $n > 0));
}
```

Found by: PHPStan `return.type` from level 7, when the PHPDoc says `list<…>`.

### 5. `PHP-CORE-06`: `+1 month` on the last days of a month skips a month

```php
<?php // Bad: 31 January gives 3 March
function nextInvoice(DateTimeImmutable $day): DateTimeImmutable
{
    return $day->modify('+1 month');
}
```

```php
<?php // Good: 31 January gives 28 February
function nextInvoice(DateTimeImmutable $day): DateTimeImmutable
{
    $next = $day->modify('first day of next month');
    $date = min((int) $day->format('j'), (int) $next->format('t'));
    return $next->setDate((int) $next->format('Y'), (int) $next->format('n'), $date);
}
```

In a series, count every date from the first one, not from the last result. Found by: read.

### 6. `PHP-CORE-07`: `createFromFormat` accepts 31 February and adds the current time

```php
<?php // Bad: "2026-02-31" becomes 3 March, at the time of the call
function parseDue(string $text): ?DateTimeImmutable
{
    return DateTimeImmutable::createFromFormat('Y-m-d', $text) ?: null;
}
```

```php
<?php // Good: "!" sets the time to 00:00, and a warning means that the date does not exist
function parseDue(string $text): ?DateTimeImmutable
{
    $day = DateTimeImmutable::createFromFormat('!Y-m-d', $text);
    $seen = DateTimeImmutable::getLastErrors();
    $warnings = $seen === false ? 0 : $seen['warning_count'];
    return $day !== false && $warnings === 0 ? $day : null;
}
```

`getLastErrors()` returns an array before 8.2 and `false` from 8.2 when there is nothing to report. Found by: `q code lang-scan` (`php-date-format-now`) for the missing `!`; the 31 February needs a reader.

### 7. `PHP-CORE-10`: `strlen` and `substr` count bytes and cut a letter in half

```php
<?php // Bad: "Trần Thị Hạnh" is cut inside a letter and is no longer valid UTF-8
function shortName(string $name): string
{
    return strlen($name) > 10 ? substr($name, 0, 10) : $name;
}
```

```php
<?php // Good: counts what a person calls a letter (needs the intl extension)
function shortName(string $name): string
{
    return grapheme_strlen($name) > 10 ? grapheme_substr($name, 0, 10) : $name;
}
```

`mb_substr` counts code points: in decomposed text (file names from macOS) it can cut off a tone mark. Found by: read.

### 8. `PHP-CORE-12`: the default escape of the CSV functions joins two fields

```php
<?php // Bad: the line "a\",7 gives one field, because \" does not end the field
function fields(string $line): array
{
    return str_getcsv($line);
}
```

```php
<?php // Good: two fields
function fields(string $line): array
{
    return str_getcsv($line, ',', '"', '');
}
```

The same argument belongs in `fgetcsv` and `fputcsv`. PHP 8.4 reports the missing argument as deprecated. Found by: read.

### 9. `PHP-CORE-14`: a rollback behind `catch (Exception)` may never run

```php
<?php // Bad: this names Shop\Exception, which does not exist, so nothing is caught
namespace Shop;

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
```

```php
<?php // Good: \Throwable also covers TypeError and other errors
namespace Shop;

function moveStock(\PDO $db, callable $work): void
{
    $db->beginTransaction();
    try {
        $work($db);
        $db->commit();
    } catch (\Throwable $e) {
        if ($db->inTransaction()) {
            $db->rollBack();
        }
        throw $e;
    }
}
```

Without the `inTransaction()` test, `rollBack()` throws when the transaction is already gone (a DDL statement in MySQL commits it), and the first error is lost. Found by: PHPStan `class.notFound` (level 0) for the wrong name; `\Exception` needs a reader.

### 10. `PHP-SEC-07`: a command line from strings is read by a shell

```php
<?php // Bad: the name "a.pdf; echo injected" starts a second command
function fileInfo(string $name): string
{
    return (string) shell_exec("ls -l $name 2>&1");
}
```

```php
<?php // Good: no shell; after "--" a name that starts with "-" is not an option
function fileInfo(string $name): string
{
    $process = proc_open(['ls', '-l', '--', $name], [1 => ['pipe', 'w']], $pipes);
    $output = (string) stream_get_contents($pipes[1]);
    fclose($pipes[1]);
    if (proc_close($process) !== 0) {
        throw new RuntimeException('ls failed');
    }
    return $output;
}
```

Found by: read.
