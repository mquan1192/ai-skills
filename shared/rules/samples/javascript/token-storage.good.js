export function saveFilter(filter) {
  localStorage.setItem("orders.filter", JSON.stringify(filter));
}
