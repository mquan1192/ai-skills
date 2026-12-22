<?php
function withTax(array $lines): array
{
    foreach ($lines as &$line) { // flagged
        if ($line > 0) {
            $line *= 1.1;
        }
    }
    foreach ($lines as $line) {
        printf("%.2f\n", $line);
    }

    return $lines;
}

function rename_all(array $names): array
{
    foreach ($names as $key => &$name) { // flagged
        $name = trim($name);
    }

    $count = count($names);
    $name = 'total';

    return [$name, $count, $names];
}
