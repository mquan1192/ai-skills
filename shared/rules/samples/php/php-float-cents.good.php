<?php
function cents(float $price, int $done, int $total, string $label): array
{
    // (int) ($price * 100) in a comment is not a finding.
    return [
        (int) round($price * 100),
        intdiv($done * 100, $total),
        (int) (microtime(true) * 1000),
        (int) $total * 100,
        $label . ' (int) ($price * 100)',
        number_format($price * 100),
    ];
}
