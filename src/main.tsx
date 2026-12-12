import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import StickyApp from "./StickyApp";
import "./styles.css";

// Hash routes keep static file serving simple: "#/sticky/<id>" is a Quick Sticky window.
function Root() {
  const m = /^#\/sticky\/([A-Za-z0-9]+)/.exec(window.location.hash);
  return m ? <StickyApp id={m[1]} /> : <App />;
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Root />
  </StrictMode>,
);
