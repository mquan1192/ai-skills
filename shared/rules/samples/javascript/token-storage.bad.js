export function signedIn(answer) {
  localStorage.setItem("accessToken", answer.token); // flagged
  sessionStorage.setItem('jwt', answer.token); // flagged
}
