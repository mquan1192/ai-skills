# Security pass (fallback)

Read only when the user asks for security and `/security-review` cannot run (no git repository, or no `origin` remote). A short list of questions about the changed lines, not an audit: a clean pass does not mean "secure".

## How

1. Start from the sensitive surface of the report. Give the questions to one fresh Explore agent with the file list, the diff and the data rule of the axis R brief. It may read callers; it never runs the code, sends a request or tries an exploit.
2. A finding needs two things: where the attacker starts (an input they control; without input, the request or copy of the code they can get) and the path from there to the line. Name both in the fix cell. One missing: a question, not a finding.
3. Findings go into the common table (`CR-NN`), rule cell `ASVS v5.0.0-1.2.4`. Critical: a stranger or ordinary user gets code execution, other people's data, money or a live secret. Major: that needs a privileged account or a rare condition. Minor: the attacker only learns details.
4. Leave out: a missing defence with no path to it, denial of service by volume alone, code that only tests run, a check that middleware already does, a placeholder or public key.
5. A secret in the code: the location only, never the value; it must be replaced, since removing the line does not take it back.
6. Last line of the "Sensitive surface" block: `Security: fallback pass only, <n> rows asked, <n> not checked; not an audit.`

## Questions

| Look at | Question | ASVS 5.0 |
|---|---|---|
| SQL, NoSQL | Is a value from outside joined into the query text instead of bound? Is a table or column name from input checked against a fixed list? | 1.2.4 |
| Shell, process, `eval` | Does input reach a shell string (`sh -c`, `shell=True`, `child_process.exec`, `system()`) or code run at run time? | 1.2.5, 1.3.2 |
| HTML, templates | Is input written as HTML (`innerHTML`, raw template output) instead of text? Is it part of the template itself? | 1.2.1, 3.2.2, 1.3.7 |
| File paths, uploads, archives | Can `../`, an absolute path or an archive entry leave the folder? Can an upload be run by the server or opened by a browser as a page? | 5.3.2, 5.3.3, 5.3.1, 3.2.1 |
| Outgoing requests | Can input choose the host, port or protocol of a request the server makes? TLS certificate check off (`verify=False`)? | 1.3.6, 12.3.2 |
| Deserialisation, XML | Does a loader that can build any type read outside data (`pickle`, unsafe `yaml.load`, `ObjectInputStream`)? Are external XML entities off? | 1.5.2, 1.5.1 |
| Login, sessions | Is a token's signature, algorithm and expiry checked before its content is used (`alg: none`, decode without verify)? A way in that skips the login (debug flag, test account)? | 9.1.1, 9.1.2, 9.2.1, 6.3.4 |
| Permission | Does every new entry point check, on the server, the right to the function and to this record? Can the caller set a field (role, owner, price) by sending it? | 8.2.1, 8.2.2, 8.3.1, 15.3.3 |
| Browser | Does a state-changing route work on GET, or on a cookie session with no anti-forgery check? Does CORS echo any `Origin`? Can input choose a redirect target? | 3.5.3, 3.5.1, 3.4.2, 3.7.2 |
| Crypto, tokens | A home-made scheme, ECB, MD5 in a signature, a password under a fast hash, a secret token from a non-crypto generator? | 11.2.1, 11.3.1, 11.4.1, 11.4.2, 11.5.1 |
| Secrets, logs, errors | A real key in code, config or code sent to the browser? A token or personal data in a log? A stack trace sent to the caller? | 13.3.1, 16.2.5, 16.5.1 |
| Failure, concurrency | Does a failed check (login, permission, payment) let the action through? Can two requests at once both pass a check on a balance, stock or one-time code? | 16.5.3, 15.4.2, 2.3.4 |
| Dependencies | A new or changed package: the registry and name the project expects? Known holes: only from an audit the user ran, never from memory; else "not checked" | 15.2.4, 15.2.1 |

Codes: requirement numbers of OWASP ASVS 5.0.0 (https://github.com/OWASP/ASVS/tree/v5.0.0/5.0/en); the questions are this plugin's own.
