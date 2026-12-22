<?php
function cents(float $price, string $typed, array $row): array
{
    return [
        (int) ($price * 100), // flagged
        (int)((float) $typed * 100), // flagged
        intval($row['price'] * 100), // flagged
        (int) (($price - 1.5) * 100), // flagged
    ];
}
