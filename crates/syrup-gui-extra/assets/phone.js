document.addEventListener("DOMContentLoaded", () => {
  const send = __SYRUP_POST__;
  if (!document.querySelector('meta[name="viewport"]')) {
    const viewport = document.createElement("meta");
    viewport.name = "viewport";
    viewport.content = "width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no";
    document.head.append(viewport);
  }
  const style = document.createElement("style");
  style.textContent = "html { overscroll-behavior: none; -webkit-text-size-adjust: 100%; -webkit-touch-callout: none }";
  document.head.prepend(style);

  const pixel = Object.assign(document.createElement("canvas"), { width: 1, height: 1 });
  const context = pixel.getContext("2d", { willReadFrequently: true });
  let sent = "";
  const sendColor = () => {
    context.clearRect(0, 0, 1, 1);
    for (const element of [document.body, document.documentElement]) {
      context.fillStyle = getComputedStyle(element).backgroundColor;
      context.fillRect(0, 0, 1, 1);
    }
    const [red, green, blue, alpha] = context.getImageData(0, 0, 1, 1).data;
    const color = `color ${red} ${green} ${blue}`;
    if (alpha < 255 || color === sent) return;
    sent = color;
    send(color);
  };
  const changes = new MutationObserver(sendColor);
  for (const element of [document.body, document.documentElement]) {
    changes.observe(element, { attributes: true });
  }
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", sendColor);
  addEventListener("load", sendColor);
  sendColor();
});
