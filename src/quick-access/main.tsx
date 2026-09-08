import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "@shared/theme.css";

// The window itself is transparent with OS acrylic behind it, so the page must not paint
// an opaque background over the blur.
document.documentElement.style.background = "transparent";
document.body.style.background = "transparent";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);
