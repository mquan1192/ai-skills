<?php
$tz = new DateTimeZone('Asia/Tokyo');
$due = DateTimeImmutable::createFromFormat('!Y-m-d', '2026-04-01', $tz);
$paid = DateTime::createFromFormat("d/m/Y|", '01/04/2026', $tz);
$at = DateTimeImmutable::createFromFormat('Y-m-d H:i:s', '2026-04-01 09:30:00', $tz);
$log = DateTimeImmutable::createFromFormat('U.u', '1775003400.250000');
// setTime and format drop the current time again.
$start = DateTimeImmutable::createFromFormat('Y-m-d', '2026-04-01', $tz)->setTime(0, 0);
$text = DateTimeImmutable::createFromFormat('d/m/Y', '01/04/2026')->format('Y-m-d');
// createFromFormat('Y-m-d', $text) in a comment is not a finding.
$help = "use createFromFormat with '!Y-m-d', not without the mark";
$format = 'Y-m-d';
$shown = $start->format($format);
