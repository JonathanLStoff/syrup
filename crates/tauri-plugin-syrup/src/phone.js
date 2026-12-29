addEventListener("message", (event) => {
  const script = event.data?.syrupScript;
  if (event.source !== window.parent || typeof script !== "string") return;
  event.stopImmediatePropagation();
  const element = document.createElement("script");
  element.textContent = script;
  document.documentElement.append(element);
  element.remove();
});
