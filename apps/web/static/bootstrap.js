import initialize from "./wasm/sov_time_web.js";

initialize().catch(() => {
  const root = document.getElementById("main");
  if (root) {
    const message = document.createElement("p");
    message.setAttribute("role", "alert");
    message.textContent = "The scheduling workbench could not load. Reload to try again.";
    root.replaceChildren(message);
  }
});
