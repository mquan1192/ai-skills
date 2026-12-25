export function onKey(event, send) {
  if (event.key === "Enter" && !event.shiftKey) { // flagged
    event.preventDefault();
    send();
  }
}
