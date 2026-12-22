<?php
function withTax(array $lines): array
{
    foreach ($lines as &$line) {
        $line *= 1.1;
    }
    unset($line);
    foreach ($lines as $line) {
        printf("%.2f\n", $line);
    }

    return $lines;
}

function last(array $lines): array
{
    foreach ($lines as &$line) {
        $line = trim($line);
    }

    return $lines;
}

function other(array $lines): string
{
    // foreach ($lines as &$line) in a comment is not a finding.
    $text = 'foreach ($lines as &$line) {';
    foreach ($lines as $line) {
        $text .= $line;
    }
    $line = 'end';

    return $text . $line;
}

function twice(array $lines): array
{
    foreach ($lines as &$line) {
        $line = trim($line);
    }
    foreach ($lines as &$line) {
        $line = strtoupper($line);
    }

    return $lines;
}

function heads(array $trees): array
{
    $all = [];
    foreach ($trees as &$tree) {
        $all[] = &$tree;
    }
    $tree = &$all[0];
    $tree = 'root';

    return $trees;
}
