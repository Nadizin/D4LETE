import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import HunterOverlay from "./components/HunterOverlay";
import "./index.css";

const isHunterWindow = window.location.hash === "#hunter";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    {isHunterWindow ? <HunterOverlay /> : <App />}
  </React.StrictMode>
);
