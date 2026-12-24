Checked with html-validate 11.30.0, Nunjucks 3.2.4 and Chromium on Linux, 2026-12-24.

# HTML: ten faults with Bad / Good pairs

A code such as `HTML-ACC-01` names a rule of the pack: `q code rules html --code HTML-ACC-01` prints it. "Found by" names the lint rule or the scan pattern that reports the fault; `read` means that only a reader finds it. Templates are written for Nunjucks; `is_http_url` and `json_for_script` are filters that the project adds, shown under the pair. A project rule wins over this file.

## Contents

1 an action on a `div` · 2 a message without a live region · 3 a table without headers · 4 `dialog open` · 5 boolean attribute · 6 error without text · 7 `disabled` in a form · 8 attribute without quotes · 9 address from outside · 10 JSON in a script

## Pairs

### 1. `HTML-ACC-01`: only the mouse can use it

```html
<!-- Bad: Tab goes past both; a screen reader reads plain text -->
<div class="btn" data-action="pay">Pay</div>
<table><tbody><tr data-href="/orders/1"><td>DH-001</td></tr></tbody></table>
```

```html
<!-- Good -->
<button type="button" data-action="pay">Pay</button>
<table><tbody><tr><td><a href="/orders/1">DH-001</a></td></tr></tbody></table>
```

A row can keep its click handler for the mouse; the link in it is what the keyboard reaches. Found by: read.

### 2. `HTML-ACC-04`: the message is never read aloud

```html
<!-- Bad: the script writes the count into an element that nothing announces -->
<div id="results"></div>
<script type="module" src="/js/add-new-count-paragraph.js"></script>
```

```html
<!-- Good -->
<p id="count" role="status"></p>
```

The element is in the page, empty, before the text comes: a `role="status"` that is added together with its text is often not read. An error that stops the user takes `role="alert"`. Found by: read.

### 3. `HTML-ACC-05`: header cells that are bold `td`

```html
<!-- Bad: a screen reader cannot say which column a number belongs to; `<th>` without `scope` is unclear in both directions -->
<table>
  <tbody>
    <tr><td><b>Item</b></td><td><b>Stock</b></td></tr>
    <tr><td>Pot</td><td>3</td></tr>
  </tbody>
</table>
<table>
  <tbody>
    <tr><th>Item</th><th>Stock</th></tr>
    <tr><th>Pan</th><td>5</td></tr>
  </tbody>
</table>
```

```html
<!-- Good -->
<table>
  <caption>Stock</caption>
  <thead>
    <tr><th scope="col">Item</th><th scope="col">Stock</th></tr>
  </thead>
  <tbody>
    <tr><th scope="row">Pot</th><td>3</td></tr>
  </tbody>
</table>
```

Found by: read; html-validate `wcag/h63` reports a `<th>` without `scope`.

### 4. `HTML-ACC-06`: a dialog that is not modal

```html
<!-- Bad: the attribute `open` shows a box: Tab walks into the page behind it, and it has no name -->
<dialog open><p>Delete the order?</p></dialog>
```

```html
<!-- Good -->
<dialog id="confirm" aria-labelledby="confirm-title"><h2 id="confirm-title">Delete the order?</h2><form method="dialog"><button type="submit" value="no">Keep</button></form></dialog>
```

The script opens it with `document.querySelector("#confirm").showModal()`. `showModal()` keeps the focus inside, closes on Esc and gives the focus back when the dialog closes. Put the focus on the harmless choice. Found by: html-validate `dialog-name` (the name only).

### 5. `HTML-CORE-06`: `disabled="false"` is disabled

```html
<!-- Bad: the attribute is there, so the button is off -->
<button type="button" disabled="false">Pay</button>
```

```html
<!-- Good -->
<button type="button" {{ "disabled" if order.paid }}>Pay</button>
```

The same holds for `checked`, `required`, `readonly`, `selected`, `hidden` and `open`. `aria-` attributes are different: they need `"true"` or `"false"`. Found by: html-validate `attribute-boolean-style`, scan `bool-false`.

### 6. `HTML-FORM-05`: an error that only has a colour

```html
<!-- Bad: nothing says what is wrong, and a screen reader does not tie the text to the field -->
<label for="phone">Phone</label> <input id="phone" name="phone" type="tel" class="red">
<p class="error">Please correct the fields in red.</p>
```

```html
<!-- Good -->
<label for="phone">Phone</label> <input id="phone" name="phone" type="tel" value="09x" aria-invalid="true" aria-describedby="phone-error">
<p id="phone-error">Write the number with 10 digits, for example 0901234567.</p>
```

The value that the user typed stays in the field. Found by: read.

### 7. `HTML-FORM-07`: a disabled field is not sent

```html
<!-- Bad: the field is missing in what the server gets -->
<form method="post" action="/orders/1"><label for="no">Order</label> <input id="no" name="no" type="text" value="DH-001" disabled> <button type="submit">Save</button></form>
```

```html
<!-- Good -->
<form method="post" action="/orders/1"><label for="no">Order</label> <input id="no" name="no" type="text" value="DH-001" readonly> <button type="submit">Save</button></form>
```

`readonly` does nothing on `select`, checkbox and radio: show the text and send a `hidden` field. The server never trusts either of them. Found by: read.

### 8. `HTML-SEC-02`: an attribute without quotes

```html
<!-- Bad: the note `x onfocus=…` is escaped and still adds an attribute that runs a script -->
<input name="note" type="text" value={{ order.note }}>
```

```html
<!-- Good -->
<input name="note" type="text" value="{{ order.note }}">
```

Escaping changes `<`, `>`, `&` and quotes, not a space. Found by: scan `unquoted-value`.

### 9. `HTML-SEC-03`: escaping lets `javascript:` through

```html
<!-- Bad: `javascript:…` holds no character that is escaped; a click runs it -->
<a href="{{ customer.website }}">Website</a>
```

```html
<!-- Good -->
{% if customer.website | is_http_url %}<a href="{{ customer.website }}">Website</a>{% endif %}
```

The filter: `(url) => ["http:", "https:"].includes(URL.parse(url)?.protocol)`. The same holds for `src`, `action` and `formaction`. Found by: read.

### 10. `HTML-SEC-04`: JSON that ends its own script

```html
<!-- Bad: a note with `</script>` ends the element, and the rest is HTML -->
<script>window.ORDERS = {{ orders | dump | safe }};</script>
```

```html
<!-- Good -->
<script type="application/json" id="orders">{{ orders | json_for_script }}</script>
```

The filter: `(value) => new nunjucks.runtime.SafeString(JSON.stringify(value).replaceAll("<", "\\u003c"))`; the script reads `JSON.parse(document.querySelector("#orders").textContent)`. The normal HTML escaping is no help in a script: the browser does not decode `&quot;` there. Found by: scan `script-data`.
