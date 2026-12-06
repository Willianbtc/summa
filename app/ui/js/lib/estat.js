// Gráficos das estatísticas (D-054). HTML/SVG puro, sem biblioteca. Regras: uma série = uma
// cor e nenhuma legenda (o título diz o que é); barras finas (≤ 24 px) com ponta arredondada e
// base reta; grade de 1 px discreta; texto sempre nas cores de texto; todo elemento com dado
// tem dica ao passar o mouse (atributo data-dica, uma dica flutuante para a tela toda).
import { h } from "./base.js";

/** "2 h 05", "45 min". */
export const fmtMin = (m) => {
  if (m > 0 && m < 0.5) return "< 1 min";
  const x = Math.round(Math.max(0, m || 0));
  return x < 60 ? `${x} min` : `${Math.floor(x / 60)} h ${String(x % 60).padStart(2, "0")}`;
};
/** Horas com uma casa: "12,4 h". */
export const fmtH = (m) => `${((m || 0) / 60).toFixed(1).replace(".", ",")} h`;
export const hora = (ms) => new Date(ms).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
const DIAS = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];
const MESES = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
export const dataCurta = (iso) => { const d = new Date(iso + "T12:00:00"); return `${DIAS[d.getDay()]}, ${d.getDate()} ${MESES[d.getMonth()]}`; };

// ---------------------------------------------------------------- a dica flutuante
let dica;
function mostrarDica(e) {
  const alvo = e.target.closest?.("[data-dica]");
  if (!alvo) { if (dica) dica.hidden = true; return; }
  dica ||= document.body.appendChild(h("div.dica-flutuante"));
  dica.textContent = alvo.dataset.dica;
  dica.hidden = false;
  const r = dica.getBoundingClientRect();
  let x = e.clientX + 14, y = e.clientY + 16;
  if (x + r.width > innerWidth - 8) x = e.clientX - r.width - 14;
  if (y + r.height > innerHeight - 8) y = e.clientY - r.height - 12;
  dica.style.transform = `translate(${x}px, ${y}px)`;
}
document.addEventListener("mousemove", mostrarDica, { passive: true });
document.addEventListener("scroll", () => dica && (dica.hidden = true), { capture: true, passive: true });

/** Passo "redondo" para o eixo (em minutos): 15 min, 30 min, 1 h, 2 h… */
function passoEixo(max) {
  for (const p of [5, 10, 15, 30, 60, 120, 180, 240, 360, 600, 1200, 2400, 6000]) if (max / p <= 4) return p;
  return 12000;
}
const rotEixo = (m) => (m < 60 ? `${m} min` : `${m / 60} h`);

/**
 * Colunas de minutos. pontos: [{ rotulo, min, data?, futuro?, dica? }].
 * op: { altura, meta (min, linha de referência), cada (rótulo a cada N), destaque (índice) }.
 */
export function colunas(pontos, { altura = 170, meta = null, cada = 1, destaque = null, cor = "var(--ouro)" } = {}) {
  const max = Math.max(meta || 0, ...pontos.map((p) => p.min || 0), 1);
  const passo = passoEixo(max), topo = Math.ceil(max / passo) * passo;
  const grade = [];
  for (let v = passo; v <= topo; v += passo) grade.push(h("div.col-grade", { style: { bottom: (100 * v) / topo + "%" } }, h("span", rotEixo(v))));
  const larg = pontos.length > 40 ? "6px" : pontos.length > 16 ? "12px" : "24px";
  const cols = pontos.map((p, i) => h("div.coluna" + (p.futuro ? ".futuro" : "") + (i === destaque ? ".destaque" : ""),
    { "data-dica": p.dica || `${p.data ? dataCurta(p.data) : p.rotulo}: ${p.futuro ? "ainda não chegou" : fmtMin(p.min)}` },
    h("i", { style: { height: p.min > 0 ? `max(2px, ${(100 * p.min) / topo}%)` : "0", width: larg, background: cor } }),
    h("span.col-rot", i % cada === 0 ? p.rotulo : "")));
  const ref = meta ? h("div.col-meta", { style: { bottom: (100 * meta) / topo + "%" }, "data-dica": `Sua meta: ${fmtMin(meta)} por dia` }, h("span", "meta")) : null;
  return h("div.colunas", { style: { height: altura + "px" } }, h("div.col-area", grade, ref, h("div.col-linha", cols)));
}

/** Barras horizontais: itens [{ nome, valor, texto, dica? }] (valor relativo, texto exibido). */
export function barrasH(itens, { cor = "var(--ouro)" } = {}) {
  const max = Math.max(...itens.map((x) => x.valor || 0), 1e-9);
  return h("div.barrash", itens.map((x) => h("div.barrah", { "data-dica": x.dica || `${x.nome}: ${x.texto}` },
    h("span.barrah-nome", x.nome),
    h("span.barrah-trilho", h("i", { style: { width: `${(100 * (x.valor || 0)) / max}%`, background: x.cor || cor } })),
    h("span.barrah-val.num", x.texto))));
}

/**
 * Linha do tempo de um dia (resumo_foco.linha ou relatorio.linha): estudo, blocos com pausas,
 * questões e calma, entre a primeira e a última atividade (com folga de 1 h).
 */
export function linhaDoTempo(L, { agora = Date.now() } = {}) {
  if (!L) return null;
  const tudo = [...(L.estudo || []).flat(), ...(L.blocos || []).flatMap((b) => [b.inicio, b.fim])];
  if (!tudo.length) return h("div.ldt-vazia.mudo", "Nada ainda hoje. Cada bloco e cada questão aparecem aqui, na hora em que aconteceram.");
  const hIni = new Date(Math.min(...tudo)).getHours(), fimDia = Math.min(L.fim, Math.max(...tudo, Math.min(agora, L.fim)));
  const ini = L.ini + Math.max(0, hIni - 1) * 3_600_000;
  const fim = Math.min(L.fim, L.ini + (new Date(fimDia - 1).getHours() + 2) * 3_600_000);
  const x = (t) => `${(100 * (Math.max(ini, Math.min(fim, t)) - ini)) / (fim - ini)}%`;
  const w = (a, b) => `${(100 * (Math.min(fim, b) - Math.max(ini, a))) / (fim - ini)}%`;
  const trilhas = [];
  // estudo (união)
  trilhas.push(h("div.ldt-trilha", h("span.ldt-nome", "Estudo"), h("div.ldt-faixa",
    (L.estudo || []).map(([a, b]) => h("i.ldt-estudo", { style: { left: x(a), width: w(a, b) }, "data-dica": `Estudo: ${hora(a)}–${hora(b)} (${fmtMin((b - a) / 60000)})` })))));
  // blocos de foco, com as pausas por cima
  const estudo = (L.blocos || []).filter((b) => b.tipo === "pomodoro" || b.tipo === "livre");
  trilhas.push(h("div.ldt-trilha", h("span.ldt-nome", "Foco"), h("div.ldt-faixa",
    estudo.map((b) => h("i.ldt-bloco" + (b.estado === "abandonado" ? ".seco" : ""), { style: { left: x(b.inicio), width: w(b.inicio, b.fim) },
      "data-dica": `${b.tipo === "livre" ? "Bloco livre" : "Pomodoro"} ${hora(b.inicio)}–${hora(b.fim)}: ${fmtMin(b.foco_ms / 60000)} de foco${b.pausas.length ? `, ${b.pausas.length} pausa${b.pausas.length > 1 ? "s" : ""}` : ""}${b.distracoes ? `, ${b.distracoes} distração(ões)` : ""}${b.nota ? `, nota ${b.nota}` : ""}${b.estado === "abandonado" ? " (desistiu)" : b.estado === "aberto" ? " (agora)" : ""}` })),
    estudo.flatMap((b) => b.pausas.map((p) => h("i.ldt-pausa", { style: { left: x(p.ini), width: w(p.ini, p.fim) }, "data-dica": `Pausa: ${p.motivo} · ${hora(p.ini)}–${hora(p.fim)} (${fmtMin((p.fim - p.ini) / 60000)})` }))))));
  // questões
  trilhas.push(h("div.ldt-trilha", h("span.ldt-nome", "Questões"), h("div.ldt-faixa",
    (L.questoes || []).map(([a, b]) => h("i.ldt-questao", { style: { left: x(a), width: w(a, b) }, "data-dica": `Questões: ${hora(a)}–${hora(b)}` })))));
  const calma = (L.blocos || []).filter((b) => b.tipo === "respiracao" || b.tipo === "meditacao");
  if (calma.length) trilhas.push(h("div.ldt-trilha", h("span.ldt-nome", "Calma"), h("div.ldt-faixa",
    calma.map((b) => h("i.ldt-calma", { style: { left: x(b.inicio), width: w(b.inicio, b.fim) }, "data-dica": `${b.tipo === "respiracao" ? "Respiração" : "Meditação"} ${hora(b.inicio)} (${fmtMin(b.foco_ms / 60000)})` })))));
  // horas
  const marcas = [];
  for (let t = ini; t <= fim; t += 3_600_000) marcas.push(h("span", { style: { left: x(t) } }, new Date(t).getHours() + "h"));
  const agoraMarca = agora > ini && agora < fim ? h("div.ldt-agora", { style: { left: x(agora) }, "data-dica": "Agora" }) : null;
  return h("div.ldt", trilhas, h("div.ldt-trilha", h("span.ldt-nome"), h("div.ldt-horas", marcas)), agoraMarca ? h("div.ldt-sobre", agoraMarca) : null);
}

/** Mapa de calor do calendário: [[AAAA-MM-DD, min], …] em colunas de semanas (seg a dom). */
export function mapaCalor(cal, { meta = 240 } = {}) {
  if (!cal?.length) return null;
  const nivel = (m) => (m <= 0 ? 0 : m < meta * 0.25 ? 1 : m < meta * 0.5 ? 2 : m < meta ? 3 : 4);
  const d0 = new Date(cal[0][0] + "T12:00:00");
  const vazio = (d0.getDay() + 6) % 7; // segunda = 0
  const cels = Array.from({ length: vazio }, () => h("i.mc-vazio"));
  const mesesRot = [];
  cal.forEach(([iso, m], k) => {
    const d = new Date(iso + "T12:00:00");
    if (d.getDate() === 1 || k === 0) mesesRot.push([Math.floor((k + vazio) / 7), MESES[d.getMonth()]]);
    cels.push(h(`i.mc-n${nivel(m)}`, { "data-dica": `${dataCurta(iso)}: ${m > 0 ? fmtMin(m) : "sem estudo"}` }));
  });
  const semanas = Math.ceil(cels.length / 7);
  return h("div.mapa-calor",
    h("div.mc-meses", { style: { gridTemplateColumns: `repeat(${semanas}, 13px)` } }, mesesRot.map(([c, n]) => h("span", { style: { gridColumn: `${c + 1} / span 3` } }, n))),
    h("div.mc-corpo", h("div.mc-dias", ["seg", "", "qua", "", "sex", "", "dom"].map((d) => h("span", d))),
      h("div.mc-grade", { style: { gridTemplateColumns: `repeat(${semanas}, 13px)` } }, cels)),
    h("div.mc-legenda", h("span", "menos"), [0, 1, 2, 3, 4].map((n) => h(`i.mc-n${n}`, { "data-dica": ["sem estudo", `até ${fmtMin(meta * 0.25)}`, `até ${fmtMin(meta * 0.5)}`, `até ${fmtMin(meta)}`, `${fmtMin(meta)} ou mais (sua meta)`][n] })), h("span", "mais")));
}

/** Linha simples (rating no período): pontos [[t, r]], com o valor inicial e final rotulados. */
export function linhaRating(pontos, { altura = 120, inicio = null } = {}) {
  const pts = [...(inicio != null && pontos.length ? [[pontos[0][0] - 1, inicio]] : []), ...pontos];
  if (pts.length < 2) return null;
  const W = 600, H = altura, pad = 8;
  const ts = pts.map((p) => p[0]), rs = pts.map((p) => p[1]);
  const t0 = Math.min(...ts), t1 = Math.max(...ts), lo = Math.min(...rs) - 10, hi = Math.max(...rs) + 10;
  const X = (t) => pad + ((W - 2 * pad) * (t - t0)) / Math.max(1, t1 - t0), Y = (r) => H - pad - ((H - 2 * pad) * (r - lo)) / Math.max(1, hi - lo);
  const d = pts.map((p, i) => `${i ? "L" : "M"}${X(p[0]).toFixed(1)} ${Y(p[1]).toFixed(1)}`).join(" ");
  const ult = pts.at(-1);
  const svg = `<svg viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" class="linha-rating"><path d="${d} L${X(ult[0]).toFixed(1)} ${H} L${X(pts[0][0]).toFixed(1)} ${H} Z" fill="var(--ouro)" opacity=".1"/><path d="${d}" fill="none" stroke="var(--ouro)" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" vector-effect="non-scaling-stroke"/></svg>`;
  const el = h("div.linha-rating-caixa", { style: { height: H + "px" } });
  el.innerHTML = svg;
  for (const [t, r] of pts.slice(1)) el.append(h("i.lr-ponto", { style: { left: `${(100 * X(t)) / W}%`, top: `${(100 * Y(r)) / H}%` }, "data-dica": `${new Date(t).toLocaleDateString("pt-BR")}: ${Math.round(r)}` }));
  return el;
}

/** Um número com rótulo e explicação (bloco de estatística). */
export function cifra(rotulo, valor, { sub = null, dica = null, tom = "" } = {}) {
  return h("div.cifra" + (tom ? "." + tom : ""), dica ? { "data-dica": dica } : {}, h("div.rotulo", rotulo), h("div.cifra-valor.num", valor), sub ? h("div.cifra-sub", sub) : null);
}
