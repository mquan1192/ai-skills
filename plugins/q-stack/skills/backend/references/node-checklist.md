# Node checklist: Express, Fastify, Hono

Numbers are plain numbers of this file, not codes of a rule pack: do not cite them in a review report that expects pack codes. Contracts, access, retries, schema changes and loading are in `backend-checklist.md`. "Source" is a key of the table at the end.

The rows were run, except the limits of file uploads and `headersSent`, with Express 5.3.0 and 4.22.3, express-session, cors, Fastify 5.12.10 and Hono 5.0.5 on Node 22.24 (2026-12-24).

| No | Rule | How to check | Source |
|---|---|---|---|
| 1 | Input: a schema for body, query and params at the edge. Express checks nothing. In 5, `req.body` is `undefined` when no parser fits the content type; in 4 it is `{}`. The query parser of 4 makes objects from `?f[x]=1`, that of 5 does not; both make an array from a repeated name. | Send no body, another content type, a name twice | EXP |
| 2 | Fastify schemas: Ajv changes the input. `"3"` becomes 3 and `null` becomes 0 for an integer; an unknown field stays unless the schema has `additionalProperties: false`, then it is removed. A `response` schema drops every field that it does not name. | Send `null`, and an extra `role` field | FAS |
| 3 | Hono: `c.req.valid("json")` is `{}` when the content type is not JSON, so the schema must have required fields. | Send JSON as `text/plain`: 400, not 200 | HON |
| 4 | Error handler: Express takes only a function with four arguments, registered after the routes. When the answer has started (`res.headersSent`), call `next(error)`. Express 4: wrap each `async` handler, or a rejection ends the process. | A route that throws and one that rejects: both give the project's error shape | EXP |
| 5 | Error text: without a handler, Express shows the stack unless `NODE_ENV` is `production`, and Fastify shows the message of a 500 always. Hono shows a fixed text. | Throw an error with a secret in its message: it is not in the answer | EXP, FAS |
| 6 | Body limit: Express 100 kB for each parser, Fastify 1 MiB (`bodyLimit`), Hono none. A file upload has its own limit for size and number. | Send more than the limit: 413 | EXP, FAS, HON |
| 7 | CORS: a fixed list. `origin: true` sends back every origin; with `credentials` every site reads answers with the cookies of the user, as far as `SameSite` lets them go along. A refused origin still reaches the handler. | `Origin: https://evil.example`: the answer has no `Access-Control-Allow-Origin` | COR |
| 8 | Cookies behind a proxy: with `Secure` and no `trust proxy`, express-session sends no cookie and no error. `trust proxy: true` takes the first address in `X-Forwarded-For`, which the caller writes: a limit per address is then worth nothing. | Read `Set-Cookie` and `req.ip` with a made-up `X-Forwarded-For` | EXP, SES |
| 9 | Session: a new id at sign-in, or an id that was planted before is signed in too. `resave: false`, `saveUninitialized: false`, a secret from the environment, a store with an expiry time. | The id before and after sign-in is not the same | SES |
| 10 | CSRF: a cookie session needs `SameSite=Lax` or stricter and a check of `Origin` or a token on every change. The `csrf()` middleware of Hono checks form content types only; a JSON route must refuse other types. | A form on another origin: 403 | HON |
| 11 | Order: middleware of Express and Hono counts only for routes registered after it. A Fastify hook inside `register` covers that plugin only; `fastify-plugin` lifts it out. | Call each protected route without a session | EXP, FAS, HON |
| 12 | Static files: serve one folder made for it, never the project folder: `package.json` and source files are readable then. | `GET /package.json`: 404 | EXP |

## Sources

All read on 2026-12-24. The sentences here are our own.

| Key | Source | Licence | Read at |
|---|---|---|---|
| EXP | [Express](https://github.com/expressjs/express) | MIT | 5.3.0 and 4.22.3, installed package |
| SES | [express-session](https://github.com/expressjs/session) | MIT | 1.19.0, installed package |
| COR | [cors](https://github.com/expressjs/cors) | MIT | 2.8.6, installed package |
| FAS | [Fastify](https://github.com/fastify/fastify) | MIT | 5.12.10, documentation in the installed package |
| HON | [Hono](https://github.com/honojs/hono) | MIT | 5.0.5, installed package |
