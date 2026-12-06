// O RELÓGIO DO FOCO (D-053). Vive fora das telas: o bloco continua enquanto você responde
// questões no Fluxo ou lê uma aula. A verdade é o bloco no banco (começo e pausas, gravados na
// hora); aqui o relógio só desenha, avisa e manda um pulso a cada 30 s (se o app fechar, o bloco
// termina no último pulso). O intervalo entre blocos não é estudo: fica só aqui (e no
// armazenamento local, para sobreviver a um recarregar).
import { api, h, toast, local, duracao } from "./base.js";
import { sino, tom, fanfarra } from "./som.js";

const PULSO_MS = 30_000;
export const R = { u: null, bloco: null, intervalo: null, ultimo: null, ouvintes: new Set(), titulo: "Summa", terminando: false };

/** Configuração do Pomodoro (a mesma da tela). */
export const cfg = () => ({ foco: 25, pausa: 5, longa: 15, cada: 4, autoPausa: true, autoBloco: false, meta: 240, ...local.ler("pomodoro", {}) });
export const minTxt = (m) => (m < 60 ? `${Math.round(m)} min` : `${Math.floor(m / 60)} h ${String(Math.round(m % 60)).padStart(2, "0")}`);

/** Milissegundos de foco do bloco até agora (do começo, menos as pausas). */
export function focoMs(b, agora = Date.now()) {
  if (!b) return 0;
  const fim = b.fim ?? agora;
  let parado = 0;
  for (const p of b.pausas || []) parado += Math.max(0, Math.min(p.fim ?? fim, fim) - p.ini);
  return Math.max(0, fim - b.inicio - parado);
}
export const pausado = (b) => !!b?.pausas?.length && b.pausas.at(-1).fim == null;
export const pausaAtualMs = (b, agora = Date.now()) => (pausado(b) ? agora - b.pausas.at(-1).ini : 0);
export const restanteMs = (b, agora = Date.now()) => (b?.planejado_ms ? b.planejado_ms - focoMs(b, agora) : null);
/** Crescimento da árvore (0–1): pomodoro pelo plano; livre por 90 min. */
export const crescimento = (b, agora = Date.now()) => Math.min(1, focoMs(b, agora) / (b?.planejado_ms || 90 * 60_000));

export function ouvir(f) { R.ouvintes.add(f); return () => R.ouvintes.delete(f); }
function avisar() { for (const f of R.ouvintes) { try { f(R); } catch (e) { console.error(e); } } }

const chaveIv = () => "intervalo:" + R.u;
function gravarIntervalo() { local.gravar(chaveIv(), R.intervalo); }

/** Ao entrar com um usuário: recupera o bloco aberto (ou avisa que ele foi fechado no último pulso). */
export async function iniciar(usuario) {
  R.u = usuario; R.bloco = null; R.ultimo = null;
  const iv = local.ler(chaveIv(), null);
  R.intervalo = iv && iv.fim > Date.now() ? iv : null;
  try {
    const r = await api("foco_aberto", { usuario });
    R.bloco = r.aberto || null;
    if (r.fechado) toast(`O Summa fechou com um bloco aberto. Ele foi guardado até o último sinal: ${minTxt(r.fechado.foco_ms / 60000)} de foco.`);
  } catch { /* sem banco ainda */ }
  avisar();
}

async function chamar(acao, extra = {}) {
  if (!R.bloco) return null;
  const b = await api(acao, { bloco: R.bloco.id, ...extra });
  R.bloco = b.estado === "aberto" ? b : null;
  avisar();
  return b;
}

/** Começa um bloco: { tipo: "pomodoro"|"livre", planejado_min, disciplina, intencao, concurso }. */
export async function comecar(op) {
  R.intervalo = null; gravarIntervalo();
  R.ultimo = null;
  R.bloco = await api("foco_comecar", { usuario: R.u, ...op });
  tom(523, 659, 0.35, 0.07);
  avisar();
  return R.bloco;
}
export const pausar = (motivo = "outro") => chamar("foco_pausar", { motivo });
export const retomar = () => chamar("foco_retomar");
export const distracao = () => chamar("foco_distracao");
export const estender = (min = 5) => chamar("foco_estender", { min });

/** Contagem de blocos concluídos no ciclo (pausa longa a cada N), por dia. */
function contarNoCiclo() {
  const hoje = new Date().toDateString();
  const c = local.ler("ciclo:" + R.u, { dia: hoje, n: 0 });
  if (c.dia !== hoje) { c.dia = hoje; c.n = 0; }
  c.n += 1;
  local.gravar("ciclo:" + R.u, c);
  return c.n;
}
export const noCiclo = () => {
  const c = local.ler("ciclo:" + R.u, null);
  return c && c.dia === new Date().toDateString() ? c.n : 0;
};

/** Termina o bloco: "concluido" | "interrompido" | "abandonado". Abre o intervalo (se ligado). */
export async function terminar(estado) {
  if (!R.bloco || R.terminando) return null;
  R.terminando = true;
  try {
    const b = await api("foco_terminar", { bloco: R.bloco.id, estado });
    R.bloco = null;
    R.ultimo = b;
    const c = cfg();
    if (estado === "abandonado") tom(392, 262, 1.2, 0.08);
    else {
      fanfarra();
      let longa = false, min;
      if (b.tipo === "pomodoro") {
        if (estado === "concluido") longa = contarNoCiclo() % c.cada === 0;
        min = longa ? c.longa : c.pausa;
      } else {
        // bloco livre (Flowtime): descanso proporcional ao foco, de 3 a 20 min
        min = Math.max(3, Math.min(20, Math.round(b.foco_ms / 60000 / 5)));
      }
      R.ultimo.pausa_sugerida = min;
      R.ultimo.longa = longa;
      if (c.autoPausa && b.foco_ms >= 5 * 60_000) comecarIntervalo(min, longa);
    }
    avisar();
    return b;
  } finally { R.terminando = false; }
}

export async function avaliar(nota, anotacao) {
  if (!R.ultimo) return;
  R.ultimo = { ...R.ultimo, ...(await api("foco_avaliar", { bloco: R.ultimo.id, nota, anotacao })), pausa_sugerida: R.ultimo.pausa_sugerida, longa: R.ultimo.longa };
  avisar();
}

export function comecarIntervalo(min, longa = false) {
  const agora = Date.now();
  R.intervalo = { ini: agora, fim: agora + min * 60_000, min, longa };
  gravarIntervalo();
  avisar();
}
export function pularIntervalo() { R.intervalo = null; gravarIntervalo(); avisar(); }

// ---------------------------------------------------------------- o tique (4 por segundo)
let ultimoPulso = 0, tinhaTitulo = false;
function titulo() {
  const agora = Date.now();
  let t = null;
  if (R.bloco) {
    if (pausado(R.bloco)) t = `⏸ ${duracao(pausaAtualMs(R.bloco, agora))} · Pausa`;
    else {
      const rest = restanteMs(R.bloco, agora);
      t = `${duracao(rest != null ? Math.max(0, rest) : focoMs(R.bloco, agora))} · Foco`;
    }
  } else if (R.intervalo) t = `${duracao(Math.max(0, R.intervalo.fim - agora))} · Intervalo`;
  if (t) { document.title = t; tinhaTitulo = true; } else if (tinhaTitulo) { document.title = R.titulo; tinhaTitulo = false; }
}
setInterval(() => {
  const agora = Date.now();
  const b = R.bloco;
  if (b) {
    if (b.tipo === "pomodoro" && b.planejado_ms && !pausado(b) && focoMs(b, agora) >= b.planejado_ms) terminar("concluido");
    if (agora - ultimoPulso > PULSO_MS) { ultimoPulso = agora; api("foco_pulso", { bloco: b.id }).catch(() => {}); }
  }
  if (R.intervalo && agora >= R.intervalo.fim) {
    R.intervalo = null; gravarIntervalo();
    sino(520, 2.2);
    toast("O intervalo acabou. Pronto para o próximo bloco?");
    const c = cfg();
    if (c.autoBloco && R.ultimo && R.ultimo.tipo === "pomodoro") {
      comecar({ tipo: "pomodoro", planejado_min: c.foco, disciplina: R.ultimo.disciplina, intencao: null, concurso: R.ultimo.concurso }).catch(() => {});
    }
  }
  titulo();
  avisar();
}, 250);

/** O chip do relógio na barra do topo (some quando não há bloco nem intervalo). */
export function chip(aoClicar) {
  const anel = h("span.relogio-anel");
  const txt = h("b.num"), rot = h("span");
  const el = h("button.relogio-chip", { title: "Voltar ao Foco", on: { click: aoClicar } }, anel, txt, rot);
  const R0 = 7, C = 2 * Math.PI * R0;
  anel.innerHTML = `<svg viewBox="0 0 18 18"><circle cx="9" cy="9" r="${R0}" class="trilho"/><circle cx="9" cy="9" r="${R0}" class="arco" stroke-dasharray="${C}"/></svg>`;
  const arco = anel.querySelector(".arco");
  ouvir(() => {
    const agora = Date.now();
    if (R.bloco) {
      const p = pausado(R.bloco);
      el.hidden = false;
      el.dataset.estado = p ? "pausa" : "foco";
      const rest = restanteMs(R.bloco, agora);
      txt.textContent = p ? duracao(pausaAtualMs(R.bloco, agora)) : duracao(rest != null ? Math.max(0, rest) : focoMs(R.bloco, agora));
      rot.textContent = p ? "pausado" : R.bloco.tipo === "livre" ? "foco livre" : "foco";
      arco.setAttribute("stroke-dashoffset", (C * (1 - crescimento(R.bloco, agora))).toFixed(2));
    } else if (R.intervalo) {
      el.hidden = false;
      el.dataset.estado = "intervalo";
      txt.textContent = duracao(Math.max(0, R.intervalo.fim - agora));
      rot.textContent = R.intervalo.longa ? "intervalo longo" : "intervalo";
      arco.setAttribute("stroke-dashoffset", (C * ((agora - R.intervalo.ini) / (R.intervalo.fim - R.intervalo.ini))).toFixed(2));
    } else el.hidden = true;
  });
  el.hidden = true;
  return el;
}
