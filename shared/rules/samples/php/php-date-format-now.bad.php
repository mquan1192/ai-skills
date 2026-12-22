<?php
$tz = new DateTimeZone('Asia/Tokyo');
$due = DateTimeImmutable::createFromFormat('Y-m-d', '2026-04-01', $tz); // flagged
$paid = DateTime::createFromFormat("d/m/Y", '01/04/2026', $tz); // flagged
$month = DateTimeImmutable::createFromFormat('Y-m', '2026-02')->format('Y-m'); // flagged
$old = date_create_from_format('Ymd', '20260401'); // flagged
$isLate = $due < new DateTimeImmutable('today', $tz);
