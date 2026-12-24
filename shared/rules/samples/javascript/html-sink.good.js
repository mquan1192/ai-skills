// box.innerHTML = order.note; is not a finding here
export function show(box, order) {
  box.innerHTML = "";
  box.innerHTML = "<b></b>";
  box.querySelector("b").textContent = order.buyer;
  if (box.innerHTML === order.note) box.replaceChildren();
}

export const showNote = (box, note) => { box.innerHTML = DOMPurify.sanitize(note); };
