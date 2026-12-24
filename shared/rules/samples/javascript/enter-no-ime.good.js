export function onKey(event, send) {
  if (event.key !== "Enter" || event.isComposing || event.keyCode === 229) return;
  event.preventDefault();
  send();
}

export const HELP = "press Enter";
