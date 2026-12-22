<?php
function guard(bool $signedIn): void
{
    if (!$signedIn) {
        header('Location: /login');
        exit;
    }
}

function go(string $id): never
{
    header("Location: /orders/$id", true, 303);
    session_write_close();
    exit(0);
}

function reply(object $response, string $url): object
{
    // header('Location: /login'); in a comment is not a finding.
    header('Content-Type: text/plain');

    return $response->header('Location: ' . $url);
}

function hint(): string
{
    return "call header with 'Location: /login' and then exit";
}

function home(bool $admin): never
{
    if ($admin) {
        header('Location: /admin');
    } else {
        header('Location: /home');
    }
    exit;
}
