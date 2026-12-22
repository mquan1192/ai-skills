# ASVS 5.0.0: which requirements for which work

Contents: [how to use](#how-to-use) · ten groups, [login and session](#login-and-session) to [data protection](#data-protection) · [the rest](#the-rest)

## How to use

- Codes are from OWASP ASVS **5.0.0** (codes differ from version 4). In the report write the full form: row `8.2.2` is `v5.0.0-8.2.2`.
- `L` is the lowest level that needs the row; a level includes the ones below it.
- The right column is a reminder, not the requirement. Before `Met` on a row that matters, open the original ([the rest](#the-rest)).
- This is a chosen subset. Never write "meets level N" from it.

## Login and session

| Code | L | Look for |
|---|---|---|
| 6.2.1 | 1 | Passwords shorter than 8 are refused; 15 is the better floor |
| 6.2.4 | 1 | New passwords are compared with a list of the most used ones |
| 6.3.1 | 1 | Guessing and stolen password lists are slowed down, the way 6.1.1 has it in writing |
| 6.3.2 | 1 | No `admin` or other factory account is left usable |
| 7.2.4 | 1 | Signing in gives a fresh session token; the old one dies |
| 3.3.1 | 1 | Cookies carry `Secure` |
| 7.4.1 | 1 | After sign-out or expiry the server itself refuses the token |
| 7.4.2 | 1 | Blocking or deleting an account ends its sessions |
| 9.1.1 | 1 | A signed token (JWT) has its signature checked before anything in it is used |
| 9.1.2 | 1 | Token algorithms: a fixed list without `none` |
| 9.2.1 | 1 | Expired or not yet valid tokens are refused |
| 6.3.3 | 2 | More than a password alone to get in |
| 6.4.3 | 2 | "Forgot password" is no way around the second factor |
| 7.3.1 | 2 | Idle sessions end; 7.3.2: so do very old ones |
| 7.5.1 | 2 | Changing mail, phone or second factor asks for a full sign-in again |
| 3.3.4 | 2 | No script reads the session cookie (`HttpOnly`) |
| 9.2.3 | 2 | A token made for another service is refused |
| 10.2.1 | 2 | OAuth client: PKCE or `state` ties the answer to the request |
| 6.3.8 | 3 | Sign-in, sign-up and reset do not reveal which accounts exist |

## Permission

| Code | L | Look for |
|---|---|---|
| 8.1.1 | 1 | The rules exist in writing: who may call what, on which records |
| 8.2.1 | 1 | Each function is closed unless a role opens it |
| 8.2.2 | 1 | Changing an id does not open someone else's record |
| 8.3.1 | 1 | The decision is made on the server; the client only hides buttons |
| 8.2.3 | 2 | Single fields have rules too (salary, role, status), for reading and writing |
| 8.4.1 | 2 | One tenant's action can never touch another tenant |
| 2.3.5 | 3 | Costly or final actions need a second person |
| 8.3.2 | 3 | Taking a right away works at once, or misuse is noticed and undone |

## Input and output

| Code | L | Look for |
|---|---|---|
| 1.2.1 | 1 | Values are escaped for the place they land in: HTML, attribute, CSS, header |
| 1.2.4 | 1 | Values are bound to queries, never joined into the text |
| 1.2.5 | 1 | No outside value inside a shell string |
| 1.3.1 | 1 | Rich text from users goes through a known sanitiser |
| 1.3.2 | 1 | No `eval` or expression engine on input |
| 1.5.1 | 1 | The XML parser does not follow external entities |
| 2.2.1 | 1 | Expected form, range or list for each value; 2.2.2: checked on the server |
| 2.3.1 | 1 | Steps of a flow cannot be skipped or reordered |
| 3.5.1 | 1 | Another site cannot make the user's browser send a changing request |
| 1.3.7 | 2 | Users never supply the template itself |
| 1.5.2 | 2 | Outside data is not turned into arbitrary object types |
| 2.3.4 | 2 | The last item in stock cannot be sold twice |
| 3.4.3 | 2 | The page tells the browser which scripts may run (CSP) |
| 3.4.4 | 2 | `nosniff` on every answer: no type guessing |

## Files

| Code | L | Look for |
|---|---|---|
| 5.2.1 | 1 | A size limit the service can bear |
| 5.2.2 | 1 | Expected extension and content that fits |
| 5.3.1 | 1 | An uploaded file is never run by the web server |
| 5.3.2 | 1 | The path on disk is made by the server, not from the sent name |
| 3.2.1 | 1 | Uploads and API answers never render as a page |
| 5.2.3 | 2 | Unpacked size and file count are checked before unpacking |
| 5.4.1 | 2 | On download the server sets the file name |
| 5.4.3 | 2 | Files from outside pass a virus scan before others get them |
| 5.3.3 | 3 | Names inside an archive cannot lead out of the folder |

## Outgoing calls

| Code | L | Look for |
|---|---|---|
| 1.3.6 | 2 | The server calls a user's URL or host only when an allow-list has it |
| 12.3.2 | 2 | Certificate checks are never switched off |
| 13.2.4 | 2 | The systems the application may call are listed and others blocked |
| 15.3.2 | 2 | Server calls stop at a redirect by default |

## API

| Code | L | Look for |
|---|---|---|
| 3.4.2 | 1 | CORS names trusted origins, and `*` only for public data |
| 3.5.3 | 1 | `GET` changes nothing |
| 15.3.1 | 1 | Answers hold chosen fields, not the whole record |
| 2.4.1 | 2 | Limits on calls that copy data out, cost money or fill storage |
| 4.1.3 | 2 | Callers cannot fake headers the proxy sets (user, address) |
| 4.3.1 | 2 | GraphQL: depth, amount or cost has a ceiling |
| 4.4.2 | 2 | WebSocket: the origin is checked when it opens |
| 15.3.3 | 2 | Only named fields can be set from a request body |

## Secrets and crypto

| Code | L | Look for |
|---|---|---|
| 11.3.2 | 1 | Current ciphers only (AES-GCM); 11.3.1: no ECB |
| 11.4.1 | 1 | Approved hash functions only; MD5 nowhere security depends on it |
| 12.2.1 | 1 | HTTPS for all public traffic, no plain fallback |
| 11.2.1 | 2 | A proven library, no home-made scheme |
| 11.4.2 | 2 | Passwords stored with a slow password hash and current settings |
| 11.5.1 | 2 | Tokens and codes come from the secure random generator; a UUID is not enough |
| 13.3.1 | 2 | Secrets live in a vault, not in code or build output |
| 13.3.4 | 3 | Secrets run out and are replaced on a plan |

## Logs and errors

| Code | L | Look for |
|---|---|---|
| 16.2.5 | 2 | No passwords or card data in logs; tokens masked or hashed |
| 16.3.1 | 2 | Sign-ins are logged, failed ones too |
| 16.3.2 | 2 | Refused access is logged |
| 16.4.1 | 2 | A line break in input cannot forge an entry |
| 16.4.2 | 2 | No one edits logs; only the authorised read them |
| 16.5.1 | 2 | The caller gets a plain message, the detail stays inside |
| 16.5.3 | 2 | When a check breaks, the answer is no |

## Dependencies and configuration

| Code | L | Look for |
|---|---|---|
| 15.1.1 | 1 | A written deadline for updating packages with holes; 15.2.1: none is past it |
| 13.4.1 | 1 | No `.git` folder reachable in production |
| 13.2.2 | 2 | Service accounts have only the rights they use |
| 13.4.2 | 2 | Debug mode off in production |
| 13.4.5 | 2 | API docs and monitoring pages are public only on purpose |
| 15.1.2 | 2 | A list of all packages and their sources (SBOM) |
| 15.2.4 | 3 | A package cannot be swapped for one with the same name elsewhere |

## Data protection

| Code | L | Look for |
|---|---|---|
| 14.2.1 | 1 | Nothing sensitive in URLs |
| 14.3.1 | 1 | After sign-out the browser keeps no private data |
| 14.1.1 | 2 | Sensitive data is listed and graded; 14.1.2: each grade has rules |
| 14.2.3 | 2 | None of it goes to trackers or other outsiders |
| 14.3.2 | 2 | Browsers are told not to cache private pages |
| 14.2.6 | 3 | Show the least needed: the last digits, not the number |
| 14.2.7 | 3 | Old data is deleted on a plan |

## The rest

ASVS 5.0.0 has 345 requirements: 70 at level 1, 183 more at level 2, 92 more at level 3. Chapters: V1 encoding, V2 validation and business logic, V3 browser, V4 API, V5 files, V6 sign-in, V7 session, V8 permission, V9 self-contained tokens, V10 OAuth and OIDC, V11 crypto, V12 TLS, V13 configuration, V14 data protection, V15 coding and architecture, V16 logs and errors, V17 WebRTC.

To look one up, or when the project must meet a level: https://github.com/OWASP/ASVS/tree/v5.0.0/5.0/en has one file per chapter. Open it only when the user allows network access, or read a copy they give; otherwise add "original not opened" to the row. Write your own sentence, never theirs (licence CC BY-SA 4.0).
