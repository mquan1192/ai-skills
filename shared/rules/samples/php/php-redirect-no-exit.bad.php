<?php
function guard(bool $signedIn): void
{
    if (!$signedIn) {
        header('Location: /login'); // flagged
    }
}

function go(string $id): void
{
    header("Location: /orders/$id", true, 303); // flagged
}

guard(isset($_SESSION['user']));
echo 'invoice list';
