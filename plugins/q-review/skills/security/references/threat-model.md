# Threat model: the method

Contents: [The system](#1-the-system) · [Trust boundaries](#2-trust-boundaries) · [Six prompts](#3-six-prompts) · [Attack path](#4-attack-path) · [Order of work](#5-priority) · [Answers](#6-answer-to-each-threat) · [Check](#7-was-it-enough) · [Example](#example)

The four questions (what are we building, what can go wrong, what will we do about it, was it enough) are Adam Shostack's, as the Threat Modeling Manifesto gives them; the six prompts are STRIDE. The wording, the tables and the rules here are this skill's own.

## 1. The system

Read before you draw: the design or ticket, the route list, the data model, the deployment files, the configuration keys (names, never values). Write short lists, not prose:

| List | Take from | Often forgotten |
|---|---|---|
| Actors | roles, clients, other systems | support staff, a former employee, a scheduled job, a partner's server |
| Entry points | routes, queues, file drops, webhooks, admin pages | password reset, import, health and debug pages, old API versions |
| Stores | database, files, cache, logs | backups, exports, browser storage, the message queue |
| Outside systems | payment, mail, sign-in, storage, a model API | the build pipeline, the package registry |
| Assets | what someone would steal, change or stop | money, the audit trail, a mail address that customers trust, computing cost |

A picture helps from about five elements up: `/q-design:diagram` draws one from the lists. For a small change, model only the change and the elements it touches.

## 2. Trust boundaries

Ask at each arrow between two elements: **who controls the sender, and what does the receiver believe without checking?** Different owner, different rights or a different network means a boundary. Usual ones:

- browser or app to server (everything sent can be forged, hidden fields and prices included);
- the public part to the admin part; one tenant to another; one user's record to another user's;
- service to service, when the called one trusts "it comes from inside";
- outside system to us: webhook, callback, uploaded or imported file, the answer of an API;
- stored data back into use: text one user saved, shown to another;
- text from outside into a language model that can call tools;
- pipeline to production: who can change what gets deployed.

In a cloud, note for each managed part what the provider secures and what stays with the project (access rules, public or private, keys).

## 3. Six prompts

Go through all six at each boundary; write a row only where the answer is a real path.

| Prompt | Ask here | Controls to look for |
|---|---|---|
| Pretend to be someone (spoofing) | What proves the caller's identity? Can the proof be stolen, guessed, replayed? | sign-in, signed webhook, short-lived token |
| Change something (tampering) | Which values does the receiver take from the sender that it should work out itself? | server-side check, signature, bound query |
| Deny it (repudiation) | If someone disputes this action in a month, what record shows it? Can the actor edit that record? | event log out of the actor's reach |
| See too much (information disclosure) | What comes back that this caller does not need: fields, errors, ids, timing, files? | owner check, chosen fields, plain errors |
| Stop it (denial of service) | Which one request costs much more than it should? What waits for ever? | size and rate limits, timeout, paging |
| Gain rights (elevation of privilege) | Where is the right checked, and is there a second way to the same action that skips the check? | one check in the service, deny by default |

Three more views, only when they fit:

- **Misuse of a valid flow**: a step skipped or repeated, two requests racing, a zero or negative amount, an action after cancellation.
- **One big goal** (take over the payment account): write the goal on top and the ways to it below, then block first the way that costs the attacker least.
- **Personal data**: can people be linked or singled out, is more kept than needed, for longer than needed, without them knowing? LINDDUN is a method for this.

## 4. Attack path

One sentence with five parts: **who** (with which rights at the start) + **entry point** + **what they do** + **why nothing stops it** + **what they gain**.

- Wrong: "The API may have access control problems."
- Right: "A signed-in customer calls `GET /invoices/{id}` with the next number; the handler loads by id only; they read another customer's invoice."

A part you do not know (you could not see the handler) makes it an open question or a `Not checked` row that names the missing part. Do not fill the gap with "probably".

One cause, several entry points: one row, with the entry points listed.

## 5. Priority

High, Medium or Low by two questions: how bad is the gain (all customers' data or money; one person's data; little), and how much does the attacker need (nothing but the network; a normal account; an insider position or luck)? Bad and easy is High. No invented scores or percentages. When two people would disagree, write the reason in the row.

## 6. Answer to each threat

| Answer | Write down |
|---|---|
| Reduce | the control, the component it sits in, how to test it (one input that must be refused) |
| Remove | the feature, field or stored data that goes away |
| Hand over | who takes it, and what stays with us: a contract does not make the attack less likely |
| Accept (proposal) | what could happen, why the other answers do not fit, who decides, when to look again |

One control in the server is worth more than three in the browser. Prefer a control the framework or the project already has to a new one.

## 7. Was it enough?

- Does the list of elements match the code or the design as it is now? Name what differs.
- Does each boundary have a row, or "no threat found" and what was looked at?
- Can each control fail in a test someone could write? If not, it is a wish.
- Which assumption, if wrong, breaks most of the table? Put it under "Open questions".
- When to redo it: a new entry point, a new kind of data, a new outside system, a change of sign-in or roles, after an incident.

## Example

A ticket: "Customers can upload a delivery photo; support staff see it in the back office."

- Elements: customer app, upload endpoint, file store, back office, support staff. Assets: other customers' photos, the session of a support user.
- Boundaries: B1 app to upload endpoint; B2 file store to back office; B3 internet to file store.

| ID | Asset | Trust boundary | Threat (attack path) | Control | Evidence |
|---|---|---|---|---|---|
| TM-01 (High) | Support session | B2 | A customer uploads an HTML file named `photo.jpg`; the store sends it with no content type and the back office links to it on its own domain; a support user opens the link and the script acts as them | Reduce: check the content is an image, send a fixed image type with `nosniff`, from a separate domain | Missing: ticket names no file check |
| TM-02 (Medium) | Photos | B3 | Anyone who guesses the running number in the file address opens another customer's photo, since the store is public | Reduce: private store, link made after an owner check | Planned: `design.md` section 4 |
| TM-03 (Low) | Service | B1 | One customer sends 2 GB files until the disk is full | Reduce: size limit before the body is read, limit per customer | Not checked: proxy settings not available |

Requirements picked for it: the group "Files" and, for TM-02, "Permission" of `asvs-selection.md`.
