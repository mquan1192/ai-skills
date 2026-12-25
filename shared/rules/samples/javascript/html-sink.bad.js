export function show(box, order) {
  box.innerHTML = `<b>${order.buyer}</b>`; // flagged
  box.innerHTML += order.note; // flagged
  box.insertAdjacentHTML("beforeend", order.note); // flagged
}
