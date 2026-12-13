// Confere o Summa no ar depois de publicar (D-068).
// 1. Cada arquivo da casca tem de chegar igual ao daqui (o SHA-256 gravado no sw.js).
// 2. Um Edge isolado (perfil novo e vazio, apagado no fim) tem de instalar o service worker da
//    versão daqui, ficar no controle da página e abrir de novo sem rede, sem erro no console.
// O painel de navegador do app do Claude não registra service worker de site externo ("An unknown
// error occurred when fetching the script"); por isso o Edge.
// Uso: node ferramentas/conferir_no_ar.mjs   (uns minutos depois do deploy; uma vez, sem laço:
// o CDN segura cópia por até 10 min, e martelar não acelera nada)
import { createHash } from "node:crypto";
import { readFileSync, mkdtempSync, rmSync, existsSync } from "node:fs";
import { spawn } from "node:child_process";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const APP = join(dirname(fileURLToPath(import.meta.url)), "..", "app");
const SITE = "https://willianbtc.github.io/summa/";
const sw = readFileSync(join(APP, "sw.js"), "utf8");
const VERSAO = sw.match(/const VERSAO = "(summa2-\w+)"/)[1];
const HASH = JSON.parse(sw.match(/const HASH = (\{[\s\S]*?\});/)[1].replace(/,\s*\}$/, "}"));
const sha = (b) => createHash("sha256").update(b).digest("hex").slice(0, 16);
const esperar = (ms) => new Promise((ok) => setTimeout(ok, ms));
let falhas = 0;

// 1. arquivos
const itens = [["sw.js", sha(readFileSync(join(APP, "sw.js")))], ["./", HASH["index.html"]], ...Object.entries(HASH)];
for (const [rel, esperado] of itens) {
  const r = await fetch(SITE + (rel === "./" ? "" : rel)).catch((e) => ({ ok: false, status: e.message, headers: new Headers() }));
  const corpo = r.ok ? Buffer.from(await r.arrayBuffer()) : null;
  if (corpo && sha(corpo) === esperado) continue;
  falhas++;
  const motivo = !corpo ? `falhou (${r.status})` : !corpo.length ? "VAZIO" : "diferente (versão velha?)";
  console.log(`  ${rel}: ${motivo} [cdn ${r.headers.get("x-cache") ?? "?"}, idade ${r.headers.get("age") ?? "?"} s]`);
}
console.log(`arquivos: ${itens.length - falhas} de ${itens.length} iguais aos daqui` +
  (falhas ? " (o CDN segura cópia por até 10 min: espere e rode de novo)" : ""));

// 2. service worker num Edge isolado
const NAVEGADOR = ["C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Google/Chrome/Application/chrome.exe"].find((p) => existsSync(p));
if (!NAVEGADOR) {
  console.log("service worker: sem Edge nem Chrome nesta máquina, não conferido");
  process.exit(falhas ? 1 : 0);
}
const perfil = mkdtempSync(join(tmpdir(), "summa-edge-"));
const PORTA = 9300 + Math.floor(Math.random() * 600);
const nav = spawn(NAVEGADOR, ["--headless=new", `--remote-debugging-port=${PORTA}`, `--user-data-dir=${perfil}`,
  "--no-first-run", "--no-default-browser-check", "about:blank"], { stdio: "ignore" });
const fechou = new Promise((ok) => nav.on("exit", ok));
try {
  let ver;
  for (let i = 0; i < 75 && !ver; i++) {
    try { ver = await (await fetch(`http://127.0.0.1:${PORTA}/json/version`)).json(); } catch { await esperar(200); }
  }
  if (!ver) throw new Error("o navegador não abriu a porta de depuração");
  const ws = new WebSocket(ver.webSocketDebuggerUrl);
  await new Promise((ok, erro) => { ws.addEventListener("open", ok, { once: true }); ws.addEventListener("error", erro, { once: true }); });
  let n = 0;
  const pend = new Map(), erros = [];
  ws.addEventListener("message", (ev) => {
    const m = JSON.parse(ev.data);
    if (m.id && pend.has(m.id)) { pend.get(m.id)(m); pend.delete(m.id); return; }
    if (m.method === "Runtime.exceptionThrown") erros.push(m.params.exceptionDetails?.exception?.description || m.params.exceptionDetails?.text);
    if (m.method === "Runtime.consoleAPICalled" && ["error", "warning"].includes(m.params.type)) erros.push(m.params.args.map((a) => a.value ?? a.description).join(" "));
    if (m.method === "Log.entryAdded" && m.params.entry.level === "error") erros.push(`${m.params.entry.text} ${m.params.entry.url ?? ""}`);
  });
  const enviar = (method, params = {}, sessionId) => new Promise((ok) => {
    const id = ++n; pend.set(id, ok); ws.send(JSON.stringify({ id, method, params, sessionId }));
  });
  const { result: { targetId } } = await enviar("Target.createTarget", { url: "about:blank" });
  const { result: { sessionId: s } } = await enviar("Target.attachToTarget", { targetId, flatten: true });
  for (const d of ["Runtime.enable", "Page.enable", "Log.enable", "Network.enable"]) await enviar(d, {}, s);
  const estado = async () => (await enviar("Runtime.evaluate", { awaitPromise: true, returnByValue: true, expression: `(async () => {
    const reg = await navigator.serviceWorker.getRegistration();
    const cache = (await caches.keys()).includes(${JSON.stringify(VERSAO)}) ? (await (await caches.open(${JSON.stringify(VERSAO)})).keys()).length : 0;
    return { ativo: reg?.active?.state ?? null, controlada: !!navigator.serviceWorker.controller, cache,
      abriu: !document.querySelector("#app > .carregando") && document.body.innerText.trim().length > 40 }; })()` }, s)).result?.result?.value;

  await enviar("Page.navigate", { url: SITE }, s);
  let e;
  for (let i = 0; i < 45; i++) {
    await esperar(1000);
    e = await estado();
    if (e?.ativo === "activated" && e.controlada && e.cache === itens.length - 1) break;
  }
  const swOk = e?.ativo === "activated" && e.controlada && e.cache === itens.length - 1;
  console.log(`service worker: ${swOk ? `${VERSAO} ativo, ${e.cache} arquivos no cache, página sob controle` : `NÃO instalou ${VERSAO} (${JSON.stringify(e)})`}`);
  await enviar("Network.emulateNetworkConditions", { offline: true, latency: 0, downloadThroughput: -1, uploadThroughput: -1 }, s);
  await enviar("Page.reload", {}, s);
  await esperar(5000);
  const off = await estado();
  console.log(`sem rede: ${off?.abriu ? "abriu" : "NÃO abriu"}`);
  console.log(`erros no console: ${erros.length ? erros.join(" | ") : "nenhum"}`);
  if (!swOk || !off?.abriu || erros.length) falhas++;
  await enviar("Browser.close");
} catch (e) {
  console.log(`service worker: não conferido (${e.message})`);
  falhas++;
  nav.kill();
}
await Promise.race([fechou, esperar(5000)]);
try { rmSync(perfil, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 }); } catch { /* o Windows às vezes segura um arquivo: fica na pasta temporária */ }
process.exit(falhas ? 1 : 0);
