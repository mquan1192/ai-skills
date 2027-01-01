# Overview: one page for the whole project (beta)

Read when: the user wants to understand a whole project, or asks for a project map, an overview page or a reading route for newcomers.

`q kb overview` writes `.qkb/exports/overview.html`. The program fills in what can be counted: the parts (packages of the
manifests, else folders), who uses whom, main files, most used functions, tests, the pages about each part, code without a
page. You write what only a reader knows, in `.qkb/overview.json`: summaries, flows, the reading route. Never write a number or
a line there; the program looks them up at each run.

## Steps

1. `q kb status`; stale → `q kb update`. No code in the index (`source_paths` of `.qkb/config.json`) → say so: the page then shows documents only.
2. `q kb overview --worksheet`: creates `.qkb/overview.json`, or adds new parts and keeps what is written.
3. Read `.qkb/exports/overview.json`, not the HTML: `parts` with `about` (found in the project) and `main` files. Large file: read the
   parts you write about.
4. Fill in `.qkb/overview.json` (below), in the language the people of the project read. Read the code or page behind every sentence; what you
   could not check stays empty. Part of `kind` `docs`: say what its pages are for after opening one or two; a file name alone is not enough.
5. `q kb overview` again. Every `⚠` line names a file, symbol or part that is not there: correct it.
6. Give the user the path of the page, how many parts have no summary, and the links you know to be missing. Suggest committing
   `.qkb/overview.json`; the page itself is made again at any time. `gaps` (code without a page) is filled in by the program.

Many parts: write first those that the most others use and those that start a flow; say which ones you left.

## `.qkb/overview.json`

```json
{
  "title": "Shop",
  "intro": "Takes orders on the web and sends them to the warehouse.",
  "parts": { "packages/api": { "name": "API", "summary": "Checks an order and stores it." } },
  "flows": [
    { "title": "A customer places an order",
      "steps": [
        { "title": "The form is sent", "text": "Empty fields are refused here.", "file": "packages/web/src/form.ts", "symbol": "submit" },
        { "title": "The order is stored", "file": "packages/api/src/orders.ts", "symbol": "OrderStore.save" }
      ] }
  ],
  "route": [ { "file": "README.md", "why": "What the shop does and for whom" } ]
}
```

- `parts`: the key is the `id` of a part. Empty `name` → the name of the package or folder; empty `summary` → the sentence found in the project.
- `summary`: one or two sentences on what the part does for the project, not how it is built.
- `flows`: two to five, each one thing that happens from start to end (a request, a job, a command), three to eight steps. `symbol` is optional.
- `route`: five to ten files in reading order, `why` = what one understands after it.
- Keep secrets and personal data out: only what looks like a password or key is masked. An unknown key stops the command (exit 2) and nothing is written.

## Limits

- Links come from manifests and from the text of the code, without a compiler: some are missing, and a dashed line is a guess from a name. Calls
  over the network, a program that starts another one, a build step that copies files, configuration and other repositories are not seen: show
  them in a flow or a summary. A link can come from a build script alone. Two packages of one name: a link that is only declared can go to
  both, or to none.
- The page is a snapshot with names of files and functions and the first sentences of documents and comments: ask before it goes to someone outside the project.
- At most 80 parts with code; the smallest packages of a larger project share one box.
- A count "guess" in a list of functions, like a dashed line, rests on the name alone: do not repeat it as a fact.
