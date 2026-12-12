import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import StickyApp from "./StickyApp";
import { TitleBar } from "./components/TitleBar";
import "./styles.css";

// Hash routes keep static file serving simple: "#/sticky/<id>" is a Quick Sticky window.
function Root() {
  const m = /^#\/sticky\/([A-Za-z0-9]+)/.exec(window.location.hash);
  if (m) return <StickyApp id={m[1]} />;
  return (
    <div className="window">
      <TitleBar />
      <div className="window-body">
        <App />
      </div>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Root />
  </StrictMode>,
);
