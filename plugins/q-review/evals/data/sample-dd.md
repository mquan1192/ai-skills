# SampleApp registration API: detailed design (DD-02)

Version 1.0 · 2026-03-09 · Status: final · Related high-level design: `sample-bd.md` FN-02

## 1. Input checks

The API checks the request in this order and returns the first failure.

| Item | Check | Message |
|---|---|---|
| email | valid address format, up to 254 characters | MSG-011 |
| password | at least 6 characters, letters and digits | MSG-013 |
| display_name | 1 to 50 characters | (none) |

The rate limit per client is described in BD §4.7.

## 2. Duplicate e-mail

The API looks up `users.email`. When a row exists, it stops and returns the message MSG-021.

## 3. Processing

1. Insert one row into `users` with `status = 'pending'`.
2. Insert one row into `profiles` with the new user id.
3. Call the MailService to send the confirmation mail (see section 5).
4. Return the response (see section 4).

Each statement is sent to the database on its own.

## 4. Response

On success the API returns HTTP 200 and the new user id as JSON: `{"id": 123}`.

## 5. Confirmation mail

After the two inserts, the API calls the MailService with the e-mail address and the display name. The MailService sends the confirmation mail. The API does not wait for the result.

## 6. Sequence

```mermaid
sequenceDiagram
    Browser->>API: POST /members
    API->>Database: insert users, insert profiles
    API->>Notifier: send confirmation
    API-->>Browser: 200 {"id"}
```

## 7. Open items

- TBD: lock-out after repeated failures (owner: product team).
