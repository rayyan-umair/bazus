// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / main
//  The smallest possible beginning.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/readex-pro";
import "@fontsource-variable/reem-kufi";
import { App } from "./App";
import { HotkeyPanel } from "./screens/HotkeyPanel";
import "./style.css";

// The desktop app draws its real window with Windows' own glass effect. In a
// browser there is nothing behind the page, so the page paints its own.
if (import.meta.env.MODE !== "desktop") document.body.classList.add("wallpaper");

const isPanel = window.location.hash === "#panel";
createRoot(document.getElementById("root")!).render(<StrictMode>{isPanel ? <HotkeyPanel /> : <App />}</StrictMode>);
