export function tell(frame, order) {
  frame.contentWindow.postMessage({ id: order.id }, "https://pay.example.com");
  new BroadcastChannel("orders").postMessage("*");
}
