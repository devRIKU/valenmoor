import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { spawn } from "node:child_process";

const ROOT = path.resolve("e:/Downloads/Game");
const WEB_DIR = path.join(ROOT, "web");
const OUT_DIR = path.join(ROOT, "artifacts");
fs.mkdirSync(OUT_DIR, { recursive: true });

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".mjs": "application/javascript; charset=utf-8",
  ".wasm": "application/wasm",
  ".css": "text/css; charset=utf-8",
  ".png": "image/png",
  ".json": "application/json",
};

function startServer() {
  return new Promise((resolve) => {
    const server = http.createServer((req, res) => {
      const urlPath = (req.url || "/").split("?")[0];
      let rel = urlPath === "/" ? "/index.html" : urlPath;
      const filePath = path.join(WEB_DIR, rel);
      if (!filePath.startsWith(WEB_DIR) || !fs.existsSync(filePath) || fs.statSync(filePath).isDirectory()) {
        res.writeHead(404);
        res.end("Not Found");
        return;
      }
      const ext = path.extname(filePath).toLowerCase();
      res.writeHead(200, { "Content-Type": MIME[ext] || "application/octet-stream" });
      fs.createReadStream(filePath).pipe(res);
    });
    server.listen(0, "127.0.0.1", () => {
      const addr = server.address();
      resolve({ server, port: addr.port });
    });
  });
}

function findChrome() {
  const candidates = [
    path.join(process.env.LOCALAPPDATA || "", "ms-playwright", "chromium-1228", "chrome-win64", "chrome.exe"),
    "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
    "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
  ];
  for (const c of candidates) {
    if (c && fs.existsSync(c)) return c;
  }
  throw new Error("No Chromium/Chrome/Edge executable found.");
}

async function connectCdp(debugPort) {
  let target = null;
  for (let i = 0; i < 40; i++) {
    try {
      const list = await fetch(`http://127.0.0.1:${debugPort}/json/list`).then((r) => r.json());
      target = list.find((t) => t.type === "page");
      if (target && target.webSocketDebuggerUrl) break;
    } catch {}
    await new Promise((r) => setTimeout(r, 250));
  }
  if (!target) throw new Error("CDP page target did not appear.");

  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((res, rej) => {
    ws.addEventListener("open", res, { once: true });
    ws.addEventListener("error", rej, { once: true });
  });

  let nextId = 1;
  const pending = new Map();
  const events = [];

  ws.addEventListener("message", (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) reject(new Error(JSON.stringify(msg.error)));
      else resolve(msg.result);
    } else if (msg.method) {
      events.push(msg);
    }
  });

  const call = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = nextId++;
      pending.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params }));
    });

  return { ws, call, events };
}

async function runScenario(chromeExe, baseUrl, scenarioName, query, screenshotBase, pressKeys = []) {
  const debugPort = 9322 + Math.floor(Math.random() * 400);
  const userDir = path.join(OUT_DIR, `chrome-profile-${scenarioName}`);
  fs.mkdirSync(userDir, { recursive: true });

  const chromeArgs = [
    `--remote-debugging-port=${debugPort}`,
    `--user-data-dir=${userDir}`,
    "--no-first-run",
    "--no-default-browser-check",
    "--window-size=1280,720",
    "--enable-unsafe-webgpu",
    "--enable-webgl",
    "--ignore-gpu-blocklist",
    `${baseUrl}${query}`,
  ];

  // Note: Headless=new preserves real GPU/WebGPU/WebGL2 in Chromium 1228+ on Windows
  chromeArgs.unshift("--headless=new");

  const proc = spawn(chromeExe, chromeArgs, { stdio: "ignore" });
  try {
    const { ws, call, events } = await connectCdp(debugPort);
    await call("Runtime.enable");
    await call("Page.enable");
    await call("Emulation.setDeviceMetricsOverride", {
      width: 1280,
      height: 720,
      deviceScaleFactor: 1,
      mobile: false,
    });

    const evalJs = async (expression) => {
      const r = await call("Runtime.evaluate", {
        expression,
        returnByValue: true,
        awaitPromise: true,
      });
      if (r.exceptionDetails) {
        throw new Error(`JS exception: ${JSON.stringify(r.exceptionDetails)}`);
      }
      return r.result?.value;
    };

    // Wait up to 45s for Bevy WASM to render >= 45 frames
    let telemetry = null;
    const deadline = Date.now() + 45_000;
    while (Date.now() < deadline) {
      telemetry = await evalJs("window.__GAME_TELEMETRY__ || null");
      if (telemetry && telemetry.total_frames >= 45) break;
      await new Promise((r) => setTimeout(r, 500));
    }

    if (!telemetry) {
      const statusText = await evalJs("document.getElementById('boot-status')?.textContent + ' | ' + document.getElementById('boot-error')?.textContent");
      throw new Error(`Telemetry never appeared for ${scenarioName}. Boot status: ${statusText}`);
    }

    const shot1 = await call("Page.captureScreenshot", { format: "png" });
    fs.writeFileSync(path.join(OUT_DIR, `${screenshotBase}_initial.png`), Buffer.from(shot1.data, "base64"));

    // Exercise keyboard interactions (e.g., teleport F2 / F3, weather M)
    const afterTelemetries = [];
    for (const keySpec of pressKeys) {
      await call("Input.dispatchKeyEvent", {
        type: "keyDown",
        key: keySpec.key,
        code: keySpec.code,
        windowsVirtualKeyCode: keySpec.vk,
        nativeVirtualKeyCode: keySpec.vk,
      });
      await new Promise((r) => setTimeout(r, 80));
      await call("Input.dispatchKeyEvent", {
        type: "keyUp",
        key: keySpec.key,
        code: keySpec.code,
        windowsVirtualKeyCode: keySpec.vk,
        nativeVirtualKeyCode: keySpec.vk,
      });
      await new Promise((r) => setTimeout(r, 2500));
      const t = await evalJs("window.__GAME_TELEMETRY__ || null");
      afterTelemetries.push({ action: keySpec.label, telemetry: t });
      const shot = await call("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(path.join(OUT_DIR, `${screenshotBase}_${keySpec.label}.png`), Buffer.from(shot.data, "base64"));
    }

    const pageErrors = events
      .filter((e) => e.method === "Runtime.exceptionThrown")
      .map((e) => e.params?.exceptionDetails?.text || "unknown exception");

    ws.close();
    return { scenarioName, telemetry, afterTelemetries, pageErrors };
  } finally {
    proc.kill("SIGKILL");
  }
}

async function main() {
  const { server, port } = await startServer();
  const baseUrl = `http://127.0.0.1:${port}/`;
  const chromeExe = findChrome();
  console.log(`Using browser: ${chromeExe}`);
  console.log(`Serving web/ at ${baseUrl}`);

  try {
    const autoRes = await runScenario(chromeExe, baseUrl, "auto", "?quality=balanced", "browser_auto", [
      { label: "highpass_f2", key: "F2", code: "F2", vk: 113 },
      { label: "sunken_coast_f3", key: "F3", code: "F3", vk: 114 },
      { label: "weather_mist_m", key: "m", code: "KeyM", vk: 77 },
    ]);
    console.log("AUTO RESULT:", JSON.stringify(autoRes, null, 2));

    const glRes = await runScenario(chromeExe, baseUrl, "webgl2", "?backend=webgl2&quality=entry", "browser_webgl2", [
      { label: "frostpeak_f4", key: "F4", code: "F4", vk: 115 },
    ]);
    console.log("WEBGL2 FALLBACK RESULT:", JSON.stringify(glRes, null, 2));

    fs.writeFileSync(
      path.join(OUT_DIR, "browser_qa_report.json"),
      JSON.stringify({ autoRes, glRes }, null, 2)
    );
  } finally {
    server.close();
  }
}

main().catch((err) => {
  console.error("BROWSER QA FAILED:", err);
  process.exit(1);
});
