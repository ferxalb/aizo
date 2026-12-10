// R002 browser benchmark driver. Serves the PUBLISHED unkernel npm package (dist/web.mjs, unkernel.wasm) + the release alpine.erofs
// to a stock Google Chrome via playwright-core, and records host-side CPU/RSS around the in-page battery (benchmarks/browser/r002_bench.html).
// usage: node r002_browser_bench.mjs --mode cold|warm --runs N --out FILE [--headed]
import http from "node:http"; import fs from "node:fs"; import path from "node:path"; import os from "node:os"; import { execFileSync } from "node:child_process";
import { chromium } from "playwright-core";
const arg = (k, d) => { const i = process.argv.indexOf("--" + k); return i < 0 ? d : (process.argv[i + 1]?.startsWith("--") || i + 1 >= process.argv.length ? true : process.argv[i + 1]); };
const MODE = arg("mode", "warm"), RUNS = +arg("runs", 5), OUT = arg("out"), HEADED = process.argv.includes("--headed");
const PKG = process.env.UK_PKG, EROFS = process.env.UK_EROFS;
if (!PKG || !EROFS || !OUT) { console.error("set UK_PKG, UK_EROFS and --out"); process.exit(2); }
const HTML = new URL("./r002_bench.html", import.meta.url).pathname;
const server = http.createServer((req, res) => {
  const u = new URL(req.url, "http://x"); let f;
  if (u.pathname === "/bench.html") f = HTML; else if (u.pathname.startsWith("/dist/")) { f = path.resolve(PKG, "." + u.pathname); if (!f.startsWith(path.resolve(PKG) + path.sep)) f = null; } else if (u.pathname === "/alpine.erofs") f = EROFS; else if (u.pathname === "/data.img" && process.env.UK_DATA) f = process.env.UK_DATA;
  if (!f || !fs.existsSync(f)) { res.writeHead(404); return res.end(); }
  const st = fs.statSync(f); const h = { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp", "Accept-Ranges": "bytes", "Content-Type": f.endsWith(".wasm") ? "application/wasm" : f.endsWith(".mjs") ? "text/javascript" : f.endsWith(".html") ? "text/html" : "application/octet-stream", "Cache-Control": "max-age=3600" };
  const m = /bytes=(\d+)-(\d*)/.exec(req.headers.range || "");
  if (m) { const a = +m[1], b = m[2] ? +m[2] : st.size - 1; res.writeHead(206, { ...h, "Content-Range": `bytes ${a}-${b}/${st.size}`, "Content-Length": b - a + 1 }); fs.createReadStream(f, { start: a, end: b }).pipe(res); }
  else { res.writeHead(200, { ...h, "Content-Length": st.size }); fs.createReadStream(f).pipe(res); }
}).listen(0, "127.0.0.1"); // R003 audit: loopback only (was all interfaces)
await new Promise((r) => server.once("listening", r)); const PORT = server.address().port;
const psRss = (pids) => { if (!pids.length) return 0; return execFileSync("ps", ["-o", "rss=", "-p", pids.join(",")]).toString().split("\n").filter(Boolean).reduce((a, b) => a + +b, 0); };
const treePids = (root) => { const out = execFileSync("ps", ["-A", "-o", "pid=,ppid="]).toString().trim().split("\n").map((l) => l.trim().split(/\s+/).map(Number)); const kids = new Map(); for (const [p, pp] of out) (kids.get(pp) ?? kids.set(pp, []).get(pp)).push(p); const all = [root], q = [root]; while (q.length) for (const k of kids.get(q.pop()) ?? []) { all.push(k); q.push(k); } return all; };
const median = (a) => [...a].sort((x, y) => x - y)[a.length >> 1];
async function procInfo(bs) { const r = await bs.send("SystemInfo.getProcessInfo"); return r.processInfo; }
async function oneRun(ctxFactory, i) {
  const { browser, ctx, close } = await ctxFactory();
  const bs = await browser.newBrowserCDPSession?.();
  const rec = { target: "unkernel-browser", mode: MODE, run: i, chrome: browser.version(), headed: HEADED, ok: false };
  try {
    const page = await ctx.newPage(); page.on("pageerror", (e) => (rec.pageerror = String(e)));
    await page.goto(`http://127.0.0.1:${PORT}/bench.html`); await page.waitForFunction("window.ready === true");
    rec.support = await page.evaluate("window.support()");
    const rootPid = (await procInfo(bs)).find((p) => p.type === "browser")?.id;
    const r0 = await page.evaluate("window.bootOnly()"); Object.assign(rec, r0);
    Object.assign(rec, await page.evaluate(`window.battery({rtt: ${+arg("rtt", 25)}, workloads: ${!process.argv.includes("--no-workloads")}})`));
    await new Promise((r) => setTimeout(r, 1000));
    const a = await procInfo(bs); const ta = Date.now(); await new Promise((r) => setTimeout(r, +arg("idle", 8) * 1000)); const b = await procInfo(bs); const tb = Date.now();
    const cpu = (l) => l.reduce((s, p) => s + p.cpuTime, 0); const rend = (l) => l.filter((p) => p.type === "renderer").reduce((s, p) => s + p.cpuTime, 0);
    rec.idle = { window_s: (tb - ta) / 1000, chrome_all_pct_of_one_cpu: 100 * (cpu(b) - cpu(a)) / ((tb - ta) / 1000), renderer_pct_of_one_cpu: 100 * (rend(b) - rend(a)) / ((tb - ta) / 1000) };
    rec.idle.chrome_all_pct_of_total = rec.idle.chrome_all_pct_of_one_cpu / os.cpus().length;
    const tree = treePids(rootPid); const rpids = b.filter((p) => p.type === "renderer").map((p) => p.id);
    rec.rss_kb = { chrome_tree: psRss(tree), renderers: psRss(rpids), n_processes: tree.length };
    rec.shutdown_ms = await page.evaluate("window.shutdown()");
    rec.ok = true;
  } catch (e) { rec.error = String(e).slice(0, 500); }
  await close(); return rec;
}
const execPath = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const launch = async (userDataDir) => chromium.launchPersistentContext(userDataDir, { executablePath: execPath, headless: !HEADED, args: ["--no-first-run", "--no-default-browser-check", "--disable-extensions"] });
const meta = { host: { os: "macOS", arch: os.arch(), cpu: os.cpus()[0].model, logical_cpus: os.cpus().length, mem_total_mib: Math.round(os.totalmem() / 2 ** 20) }, unkernel: "0.3.0-261208-e33fa0c", accel: "none (wasm in Chrome/V8)", guest_arch: "aarch64" };
const outRows = [];
if (MODE === "cold") {
  for (let i = 1; i <= RUNS; i++) { // fresh profile => no HTTP/code cache => wasm compile from scratch
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "uk-chrome-")); 
    const rec = await oneRun(async () => { const ctx = await launch(dir); return { browser: ctx.browser(), ctx, close: async () => { await ctx.close(); fs.rmSync(dir, { recursive: true, force: true }); } }; }, i);
    outRows.push({ ...meta, ...rec }); fs.appendFileSync(OUT, JSON.stringify({ ...meta, ...rec }) + "\n"); console.log(i, rec.ok, Math.round(rec.boot_to_prompt_ms ?? -1), rec.error ?? "");
  }
} else { // warm: one browser profile, first (cache-priming) load discarded, then RUNS fresh tabs
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "uk-chrome-")); const ctx = await launch(dir); const mk = async () => ({ browser: ctx.browser(), ctx, close: async () => {} });
  const prime = await oneRun(mk, 0); console.log("prime (discarded)", prime.ok, Math.round(prime.boot_to_prompt_ms ?? -1), prime.error ?? "");
  for (let i = 1; i <= RUNS; i++) { for (const p of ctx.pages()) await p.close().catch(() => {}); const rec = await oneRun(mk, i); fs.appendFileSync(OUT, JSON.stringify({ ...meta, ...rec }) + "\n"); console.log(i, rec.ok, Math.round(rec.boot_to_prompt_ms ?? -1), rec.error ?? ""); }
  await ctx.close(); fs.rmSync(dir, { recursive: true, force: true });
}
server.close();
// R003 audit: exit status reflects the runs (was always 0).
const lines = fs.readFileSync(OUT, "utf8").trim().split("\n").map((l) => JSON.parse(l)).filter((r) => r.mode === MODE);
process.exit(lines.slice(-RUNS).every((r) => r.ok) ? 0 : 1);
