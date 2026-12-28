const statusEl = document.getElementById("boot-status");
const errorEl = document.getElementById("boot-error");
const overlayEl = document.getElementById("boot-overlay");

function setStatus(msg) {
  if (statusEl) statusEl.textContent = msg;
  console.info("[Valenmoor Boot]", msg);
}

async function detectPreferredBackend() {
  const params = new URLSearchParams(window.location.search);
  const forced = (params.get("backend") || "").toLowerCase();
  if (forced === "webgl2" || forced === "webgl") {
    return { backend: "webgl2", reason: "query override (?backend=webgl2)" };
  }
  if (forced === "webgpu") {
    return { backend: "webgpu", reason: "query override (?backend=webgpu)" };
  }

  if (typeof navigator !== "undefined" && navigator.gpu) {
    try {
      const adapter = await navigator.gpu.requestAdapter({
        powerPreference: "high-performance",
      });
      if (adapter) {
        return { backend: "webgpu", reason: "WebGPU adapter available" };
      }
    } catch (err) {
      console.warn("WebGPU probe failed, falling back to WebGL2:", err);
    }
  }
  return { backend: "webgl2", reason: "WebGPU unavailable — falling back to WebGL2" };
}

async function launch() {
  const selection = await detectPreferredBackend();
  window.__VALENMOOR_SELECTED_BACKEND__ = selection.backend;
  setStatus(`Selected ${selection.backend.toUpperCase()} (${selection.reason}). Loading WASM engine...`);

  const modulePath =
    selection.backend === "webgpu"
      ? "./pkg-webgpu/game_app.js"
      : "./pkg-webgl2/game_app.js";

  try {
    const mod = await import(modulePath);
    await mod.default();
  } catch (err) {
    // Bevy's winit runner throws a sentinel exception ("Using exceptions for control flow")
    // when starting the browser event loop; treat non-control-flow errors as real failures.
    const msg = String(err || "");
    if (!msg.includes("Using exceptions for control flow")) {
      console.error("Failed during WebGPU/WASM launch:", err);
      if (selection.backend === "webgpu") {
        setStatus("WebGPU runtime init failed; retrying with WebGL2 fallback...");
        window.__VALENMOOR_SELECTED_BACKEND__ = "webgl2";
        try {
          const fallback = await import("./pkg-webgl2/game_app.js");
          await fallback.default();
        } catch (fallbackErr) {
          const fmsg = String(fallbackErr || "");
          if (!fmsg.includes("Using exceptions for control flow")) {
            if (errorEl) errorEl.textContent = fmsg;
            return;
          }
        }
      } else {
        if (errorEl) errorEl.textContent = msg;
        return;
      }
    }
  }

  if (overlayEl) {
    overlayEl.classList.add("hidden");
  }
}

launch();
