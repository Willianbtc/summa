// FOCO — respiração guiada, pomodoro e meditação. Tudo local, sem distração.
//
// Respiração: a contagem na tela É a respiração. Inspirando, os números sobem (1, 2, 3, 4);
// soltando, descem (4, 3, 2, 1); segurando, pontos acendem um por segundo. Toda fase dura um
// número inteiro de segundos, para a contagem ser exata. A bolha segue o volume do pulmão numa
// curva de seno (começa e termina devagar, como o ar de verdade); o anel em volta é o ciclo
// inteiro: cada arco uma fase, cada risco um segundo, o ponto claro é o agora. Um único relógio
// (acumulado só enquanto roda) move tudo: pausar congela no ponto exato e a contagem nunca se
// desencontra da bolha.
import { api, h, icone, limpar, duracao, nativo, toast, local } from "../lib/base.js";
import { S } from "../app.js";

// ------------------------------------------------------------ som (Web Audio, sem arquivos)
let audio;
const somLigado = () => local.ler("foco-som", true);
function tom(f0, f1 = f0, dur = 1.2, vol = 0.12) {
  if (!somLigado()) return;
  try {
    audio ||= new AudioContext();
    if (audio.state === "suspended") audio.resume();
    const t = audio.currentTime, o = audio.createOscillator(), g = audio.createGain();
    o.type = "sine";
    o.frequency.setValueAtTime(f0, t);
    if (f1 !== f0) o.frequency.exponentialRampToValueAtTime(f1, t + dur * 0.85);
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(vol, t + 0.05);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
    o.connect(g).connect(audio.destination);
    o.start(t); o.stop(t + dur + 0.05);
  } catch { /* sem áudio: tudo bem */ }
}
const sino = (f = 660, dur = 1.8) => tom(f, f, dur, 0.2);
const minTxt = (m) => (m < 60 ? `${Math.round(m)} min` : `${Math.floor(m / 60)}h${String(Math.round(m % 60)).padStart(2, "0")}`);

// ------------------------------------------------------------ padrões de respiração
// tipo de fase → rótulo, como a contagem anda, volume do pulmão ao fim (0 vazio … 1 cheio), cor
const TIPOS = {
  inspira: { rotulo: "Inspire", conta: "sobe", vol: 1, cor: "#D9A441" },
  mais: { rotulo: "Mais um pouco", conta: "mais", vol: 1, cor: "#F3CD74" },
  segura: { rotulo: "Segure", conta: "pontos", cor: "#BFA36A" },
  solta: { rotulo: "Solte", conta: "desce", vol: 0, cor: "#7B95FF" },
  vazio: { rotulo: "Segure vazio", conta: "pontos", cor: "#5A6AB0" },
};
const PADROES = {
  coerente: {
    nome: "Coerente", fases: [["inspira", 5], ["solta", 5]],
    desc: "Seis respirações por minuto, sem pausa. É perto da frequência de ressonância do coração e aumenta a variabilidade cardíaca, o termômetro do freio do estresse (Lehrer & Gevirtz, 2014). Serve a qualquer hora, inclusive entre blocos de estudo.",
    dicas: { inspira: "pelo nariz, enchendo a barriga", solta: "devagar, sem empurrar" },
  },
  suspiro: {
    nome: "Suspiro cíclico", fases: [["inspira", 3, 0.8], ["mais", 1], ["solta", 6]],
    desc: "Inspire pelo nariz, complete com um gole curto de ar e solte longo pela boca. Cinco minutos por dia melhoraram o humor e baixaram a respiração de repouso mais que a meditação (Balban et al., 2023, Cell Reports Medicine). O jeito mais rápido de baixar a ansiedade.",
    dicas: { inspira: "pelo nariz", mais: "mais um gole de ar, pelo nariz", solta: "longo, pela boca" },
  },
  quadrada: {
    nome: "Quadrada", fases: [["inspira", 4], ["segura", 4], ["solta", 4], ["vazio", 4]],
    desc: "Quatro tempos iguais: inspire, segure cheio, solte, segure vazio. Ritmo lento e regular que prende a atenção na contagem; bom para entrar em foco ou antes da prova.",
    dicas: { inspira: "pelo nariz", segura: "sem travar a garganta", solta: "devagar", vazio: "ombros soltos" },
  },
  r478: {
    nome: "4-7-8", fases: [["inspira", 4], ["segura", 7], ["solta", 8]],
    desc: "Inspire 4, segure 7, solte 8. A expiração longa puxa o freio do coração (nervo vago); boa para dormir na véspera. Faltou ar? Use a coerente.",
    dicas: { inspira: "pelo nariz, em silêncio", segura: "cheio, sem forçar", solta: "pela boca, num sopro" },
  },
  sua: {
    nome: "Sua", fases: null,
    desc: "Monte o seu ritmo. Soltar mais devagar do que inspira acalma; tempos iguais mantêm alerta. Pausa 0 = sem pausa.",
    dicas: {},
  },
};
const SUA_PADRAO = { inspira: 4, segura: 0, solta: 6, vazio: 0 };

function fasesDe(chave) {
  let cru = PADROES[chave].fases;
  if (!cru) {
    const s = { ...SUA_PADRAO, ...local.ler("resp-sua", {}) };
    cru = [["inspira", Math.max(1, s.inspira)], ["segura", s.segura], ["solta", Math.max(1, s.solta)], ["vazio", s.vazio]].filter(([, n]) => n > 0);
  }
  let ini = 0;
  const F = cru.map(([tipo, s, vol]) => {
    const f = { tipo, s, ...TIPOS[tipo], vol: vol ?? TIPOS[tipo].vol, iniMs: ini * 1000, fimMs: (ini + s) * 1000, iniSeg: ini };
    ini += s;
    return f;
  });
  // volume no fim de cada fase (segurar mantém o anterior); o início é o fim da fase anterior
  for (let k = 0; k < 2 * F.length; k++) {
    const i = k % F.length, ant = F[(i + F.length - 1) % F.length];
    if (F[i].vol == null) F[i].vol = ant.vol ?? 0;
  }
  F.forEach((f, i) => (f.vIni = F[(i + F.length - 1) % F.length].vol));
  return F;
}
const rotuloRitmo = (F) => F.map((f) => (f.tipo === "mais" ? "+" + f.s : f.s)).join(" · ").replace(" · +", " + ");

// ------------------------------------------------------------ tela
export async function render(el, params) {
  const tituloOriginal = document.title;
  const palco = h("div.foco-palco");
  const abas = h("div.foco-abas");
  const hoje = h("div.foco-hoje");
  el.append(h("div.foco-topo", abas, h("button.btn.fantasma.peq", { title: "Tela cheia", on: { click: () => nativo.telaCheia() } }, icone("cheia"), "Tela cheia")), palco, hoje);

  async function atualizarHoje() {
    try {
      const r = await api("resumo_foco", { usuario: S.usuario.id });
      const m = (k) => r.hoje[k] || 0, max = Math.max(1, ...r.dias);
      const partes = [];
      if (m("pomodoro")) partes.push(`${minTxt(m("pomodoro"))} de foco (${r.blocos} bloco${r.blocos > 1 ? "s" : ""})`);
      if (m("respiracao")) partes.push(`${minTxt(m("respiracao"))} respirando`);
      if (m("meditacao")) partes.push(`${minTxt(m("meditacao"))} meditando`);
      const dias = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"], hojeD = new Date().getDay();
      limpar(hoje,
        h("div", h("span.rotulo", "Hoje"), h("span", partes.length ? partes.join(" · ") : "nada ainda: um bloco começa com um clique")),
        h("div.foco-semana", { title: "Minutos de foco, respiração e meditação nos últimos 7 dias" },
          r.dias.map((d, i) => h("div", h("i", { style: { height: (3 + (25 * d) / max).toFixed(1) + "px" }, class: i === 6 ? "hoje" : null }), h("span", dias[(hojeD + i + 1) % 7])))));
    } catch { hoje.replaceChildren(); }
  }

  const opcoes = [["respiracao", "Respiração", "respirar"], ["pomodoro", "Pomodoro", "foco"], ["meditacao", "Meditação", "alvo"]];
  let atual = null, ctl = { parar() {} };
  function trocar(k) {
    ctl.parar(); atual = k; local.gravar("foco-aba", k);
    limpar(abas, opcoes.map(([v, t, ic]) => h("button" + (v === atual ? ".sel" : ""), { on: { click: () => trocar(v) } }, icone(ic), t)));
    ctl = { respiracao, pomodoro, meditacao }[k]();
  }

  // teclado: espaço começa/pausa, R recomeça, S pula (pomodoro)
  function tecla(e) {
    if (!document.body.contains(el)) return document.removeEventListener("keydown", tecla);
    if (e.ctrlKey || e.metaKey || e.altKey || document.querySelector(".modal-fundo, .paleta-fundo")) return;
    if (/^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName)) return;
    const k = e.key.toLowerCase();
    // o botão focado não pode receber o mesmo espaço (seria um clique a mais, desfazendo)
    if (k === " ") { e.preventDefault(); if (e.target !== document.body) e.target.blur?.(); ctl.alternar?.(); }
    else if (k === "r") ctl.reiniciar?.();
    else if (k === "s") ctl.pular?.();
  }
  document.addEventListener("keydown", tecla);

  function botaoSom() {
    const b = h("button.btn.fantasma", { title: "Som das fases (liga/desliga)" });
    const pintar = () => limpar(b, icone(somLigado() ? "som" : "mudo"), somLigado() ? "Som" : "Mudo");
    b.addEventListener("click", () => { local.gravar("foco-som", !somLigado()); pintar(); if (somLigado()) tom(440, 523, 0.5, 0.1); });
    pintar();
    return b;
  }
  const registrar = (tipo, minutos) => minutos >= 0.25 && api("registrar_foco", { usuario: S.usuario.id, tipo, minutos }).then(atualizarHoje).catch(() => {});
  const vivo = (n) => document.body.contains(n);

  // ---------------------------------------------------------- respiração
  function respiracao() {
    let chave = local.ler("resp-padrao", "coerente");
    if (!PADROES[chave]) chave = "coerente";
    let F = fasesDe(chave), L = F.at(-1).fimMs;
    let t = 0, rodando = false, comecou = false, fim = false, ultimo = 0, raf = 0, registrado = false;
    let iAnt = -1, cicloAnt = -1, numAnt = null;
    let minutos = local.ler("resp-min", 5);

    const R = 182, C = 2 * Math.PI * R, FOLGA = 6;
    const anel = h("div.resp-anel");
    const bolha = h("div.resp-bolha"), brilho = h("div.resp-brilho");
    const num = h("div.resp-num.num"), pontos = h("div.resp-pontos"), fase = h("div.resp-fase"), dica = h("div.resp-dica");
    const centro = h("div.resp-centro", num, pontos, fase, dica);
    const cena = h("div.resp-cena", brilho, bolha, anel, centro);
    const info = h("div.resp-info.num");
    const btn = h("button.btn.prim.grande", { on: { click: () => alternar() } });
    const reiniciarBtn = h("button.btn.fantasma", { title: "Recomeçar (R)", on: { click: () => reiniciar() } }, icone("recomecar"), "Recomeçar");
    const padroes = h("div.resp-padroes"), duracoes = h("div.linha.resp-duracoes"), desc = h("p.foco-desc"), sua = h("div.resp-sua");

    function montarAnel() {
      let s = `<svg viewBox="0 0 400 400">`;
      for (const f of F) {
        const ini = (f.iniMs / L) * C, len = Math.max(1, (f.s * 1000 / L) * C - FOLGA);
        s += `<circle class="trilho" cx="200" cy="200" r="${R}" stroke="${f.cor}" stroke-dasharray="${len} ${C}" stroke-dashoffset="${-ini}"/>`;
        s += `<circle class="cheio" cx="200" cy="200" r="${R}" stroke="${f.cor}" stroke-dasharray="0 ${C}" stroke-dashoffset="${-ini}" data-len="${len}"/>`;
      }
      const n = L / 1000;
      for (let k = 0; k < n; k++) {
        const a = (k / n) * 2 * Math.PI, r1 = R + 13, r2 = R + (F.some((f) => f.iniSeg === k) ? 21 : 17);
        s += `<line class="risco" x1="${200 + r1 * Math.cos(a)}" y1="${200 + r1 * Math.sin(a)}" x2="${200 + r2 * Math.cos(a)}" y2="${200 + r2 * Math.sin(a)}"/>`;
      }
      s += `<circle class="cabeca" cx="${200 + R}" cy="200" r="7"/></svg>`;
      anel.innerHTML = s;
    }

    const alvoCiclos = () => (minutos ? Math.max(1, Math.round((minutos * 60000) / L)) : 0);
    function onde(tt) {
      const ciclo = Math.floor(tt / L), pos = tt - ciclo * L;
      let i = 0;
      while (i < F.length - 1 && pos >= F[i].fimMs) i++;
      const f = F[i], dentro = pos - f.iniMs;
      return { ciclo, pos, i, f, p: Math.min(1, dentro / (f.s * 1000)), seg: Math.min(f.s - 1, Math.floor(dentro / 1000)) };
    }
    const suave = (p) => (1 - Math.cos(Math.PI * p)) / 2;

    function somDaFase(f) {
      const d = Math.min(1.6, f.s * 0.8);
      if (f.tipo === "inspira") tom(294, 440, d, 0.09);
      else if (f.tipo === "mais") tom(440, 523, 0.5, 0.07);
      else if (f.tipo === "solta") tom(440, 262, d, 0.09);
      else tom(392, 392, 0.3, 0.05);
    }
    function mostrarNumero(txt, eNum = true) {
      if (txt === numAnt) return;
      numAnt = txt;
      num.textContent = txt;
      num.classList.toggle("simbolo", !eNum);
      num.classList.remove("bate"); void num.offsetWidth; num.classList.add("bate");
    }

    function desenhar() {
      if (!comecou) {
        cena.style.setProperty("--cor", F[0].cor);
        bolha.style.transform = brilho.style.transform = "scale(.5)";
        brilho.style.opacity = ".25";
        mostrarNumero(""); pontos.replaceChildren();
        fase.textContent = "Pronto?";
        dica.textContent = "Espaço ou o botão para começar";
        anel.querySelectorAll(".cheio").forEach((c) => c.setAttribute("stroke-dasharray", `0 ${C}`));
        anel.querySelector(".cabeca").setAttribute("transform", "rotate(0 200 200)");
        const rpm = 60000 / L;
        info.textContent = `${Number.isInteger(rpm) ? rpm : rpm.toFixed(1).replace(".", ",")} respirações por minuto · ${rotuloRitmo(F)}${minutos ? ` · ${alvoCiclos()} ciclos em ~${minutos} min` : " · sem limite"}`;
        return;
      }
      const alvo = alvoCiclos();
      if (!fim && alvo && t >= alvo * L) return terminar();
      if (fim) {
        bolha.style.transform = brilho.style.transform = "scale(.5)";
        brilho.style.opacity = ".25";
        anel.querySelectorAll(".cheio").forEach((c) => c.setAttribute("stroke-dasharray", `${c.dataset.len} ${C}`));
        anel.querySelector(".cabeca").setAttribute("transform", "rotate(360 200 200)");
        const n = Math.round(t / L);
        info.textContent = `Pronto: ${n} ciclo${n === 1 ? "" : "s"} em ${duracao(t)}`;
        return;
      }
      const e = onde(t), f = e.f;
      if (e.i !== iAnt || e.ciclo !== cicloAnt) {
        if (rodando && !fim) somDaFase(f);
        iAnt = e.i; cicloAnt = e.ciclo;
        cena.style.setProperty("--cor", f.cor);
        fase.textContent = f.rotulo;
        dica.textContent = PADROES[chave].dicas[f.tipo] || "";
        pontos.replaceChildren(...(f.conta === "pontos" ? Array.from({ length: f.s }, () => h("i")) : []));
        if (f.conta === "pontos") mostrarNumero("", false);
      }
      if (f.conta === "sobe") mostrarNumero(String(e.seg + 1));
      else if (f.conta === "desce") mostrarNumero(String(f.s - e.seg));
      else if (f.conta === "mais") mostrarNumero("+", false);
      else pontos.querySelectorAll("i").forEach((p, k) => p.classList.toggle("aceso", k <= e.seg));

      const v = f.vIni + (f.vol - f.vIni) * suave(e.p);
      const esc = (0.5 + 0.5 * v).toFixed(4);
      bolha.style.transform = brilho.style.transform = `scale(${esc})`;
      brilho.style.opacity = (0.25 + 0.55 * v).toFixed(3);
      anel.querySelectorAll(".cheio").forEach((c, j) => {
        const len = +c.dataset.len, cheio = j < e.i ? len : j > e.i ? 0 : Math.min(len, ((e.p * F[j].s * 1000) / L) * C);
        c.setAttribute("stroke-dasharray", `${cheio} ${C}`);
      });
      anel.querySelector(".cabeca").setAttribute("transform", `rotate(${((e.pos / L) * 360).toFixed(2)} 200 200)`);
      info.textContent = `Ciclo ${e.ciclo + 1}${alvo ? ` de ${alvo}` : ""} · ${duracao(t)}${alvo ? ` de ${duracao(alvo * L)}` : ""}`;
    }

    function quadro() {
      raf = 0;
      if (!vivo(cena)) return;
      if (rodando) { const agora = performance.now(); t += agora - ultimo; ultimo = agora; }
      desenhar();
      if (rodando) raf = requestAnimationFrame(quadro);
    }
    function pintarBotao() {
      limpar(btn, fim ? [icone("recomecar"), "De novo"] : rodando ? [icone("pausa"), "Pausar"] : comecou ? [icone("jogar"), "Continuar"] : [icone("jogar"), "Começar"],
        h("span.tecla", "Espaço"));
      reiniciarBtn.style.visibility = comecou ? "visible" : "hidden";
    }
    function alternar() {
      if (fim) { reiniciar(); return alternar(); }
      rodando = !rodando; comecou = true;
      if (rodando) { ultimo = performance.now(); if (t === 0) iAnt = -1; if (!raf) raf = requestAnimationFrame(quadro); }
      document.title = rodando ? "Respirando · Summa" : tituloOriginal;
      pintarBotao(); desenhar();
    }
    function guardar() {
      if (!registrado && t > 15000) { registrado = true; registrar("respiracao", t / 60000); }
    }
    function terminar() {
      fim = true; rodando = false; t = alvoCiclos() * L;
      sino(523, 3); guardar();
      cena.style.setProperty("--cor", F[0].cor);
      fase.textContent = "Pronto"; dica.textContent = "Repare como o corpo está agora.";
      mostrarNumero("✓", false); pontos.replaceChildren();
      document.title = tituloOriginal;
      pintarBotao(); desenhar();
    }
    function reiniciar() {
      guardar();
      rodando = false; comecou = false; fim = false; t = 0; registrado = false; iAnt = cicloAnt = -1; numAnt = null;
      document.title = tituloOriginal;
      pintarBotao(); desenhar();
    }
    function escolher(k) {
      reiniciar();
      chave = k; local.gravar("resp-padrao", k);
      F = fasesDe(k); L = F.at(-1).fimMs;
      montarAnel(); montar(); desenhar();
    }
    function montar() {
      limpar(padroes, Object.entries(PADROES).map(([k, p]) =>
        h("button.resp-padrao" + (k === chave ? ".sel" : ""), { on: { click: () => escolher(k) } }, h("b", p.nome), h("span.num", rotuloRitmo(fasesDe(k))))));
      limpar(duracoes, h("span.rotulo", "Duração"), [1, 3, 5, 10, 0].map((m) =>
        h("span.chip.clicavel.num" + (m === minutos ? ".sel" : ""), { on: { click: () => { minutos = m; local.gravar("resp-min", m); montar(); desenhar(); } } }, m ? `${m} min` : "livre")));
      desc.textContent = PADROES[chave].desc;
      if (chave === "sua") {
        const s = { ...SUA_PADRAO, ...local.ler("resp-sua", {}) };
        const campo = (k, rot, min) => h("div.passo", h("span.rotulo", rot),
          h("button.btn.peq", { on: { click: () => mudar(k, -1, min) } }, "−"), h("b.num", String(s[k])), h("button.btn.peq", { on: { click: () => mudar(k, 1, min) } }, "+"));
        const mudar = (k, d, min) => { s[k] = Math.max(min, Math.min(12, s[k] + d)); local.gravar("resp-sua", s); escolher("sua"); };
        limpar(sua, campo("inspira", "Inspire", 1), campo("segura", "Segure", 0), campo("solta", "Solte", 1), campo("vazio", "Vazio", 0));
        sua.hidden = false;
      } else sua.hidden = true;
    }

    montarAnel(); montar(); pintarBotao(); desenhar();
    limpar(palco, h("div.resp", padroes, cena, info, h("div.linha.resp-botoes", reiniciarBtn, btn, botaoSom()), sua, duracoes, desc));
    return {
      parar() { guardar(); rodando = false; cancelAnimationFrame(raf); raf = 0; document.title = tituloOriginal; },
      alternar, reiniciar,
    };
  }

  // ---------------------------------------------------------- pomodoro
  function pomodoro() {
    const cfg = { foco: 25, pausa: 5, longa: 15, cada: 4, ...local.ler("pomodoro", {}) };
    let fase = "foco", restante = cfg.foco * 60000, rodando = false, ultimo = 0, feitos = 0, comecou = false;
    const NOMES = { foco: "Foco", pausa: "Pausa", longa: "Pausa longa" };
    const CORES = { foco: "#D9A441", pausa: "#3DBE84", longa: "#5BA7E8" };
    const R = 160, C = 2 * Math.PI * R;
    const a = h("div.anel.pomo");
    a.innerHTML = `<svg viewBox="0 0 360 360"><circle cx="180" cy="180" r="${R}" fill="none" stroke="#1D2127" stroke-width="12"/><circle class="arco" cx="180" cy="180" r="${R}" fill="none" stroke-width="12" stroke-linecap="round" stroke-dasharray="${C}"/></svg>`;
    const tempo = h("div.tempo.num"), rot = h("div.rotulo"), blocos = h("div.pomo-blocos");
    a.append(h("div.centro", h("div", rot, tempo, blocos)));
    const btn = h("button.btn.prim.grande", { on: { click: () => alternar() } });
    const reiniciarBtn = h("button.btn.fantasma", { title: "Recomeçar esta fase (R)", on: { click: () => reiniciar() } }, icone("recomecar"), "Recomeçar");
    const pularBtn = h("button.btn.fantasma", { title: "Pular para a próxima fase (S)", on: { click: () => pular() } }, icone("pular"), "Pular");
    const presets = h("div.linha.resp-duracoes"), ajuste = h("div.resp-sua");
    ajuste.hidden = true;
    const total = () => cfg[fase] * 60000;

    function pintarBotao() {
      limpar(btn, rodando ? [icone("pausa"), "Pausar"] : comecou ? [icone("jogar"), "Continuar"] : [icone("jogar"), fase === "foco" ? "Começar o bloco" : "Começar a pausa"], h("span.tecla", "Espaço"));
    }
    function desenhar() {
      const arco = a.querySelector(".arco");
      arco.setAttribute("stroke", CORES[fase]);
      arco.setAttribute("stroke-dashoffset", (C * (1 - Math.max(0, restante) / total())).toFixed(2));
      tempo.textContent = duracao(Math.max(0, restante));
      rot.textContent = NOMES[fase] + (fase === "foco" ? ` · bloco ${(feitos % cfg.cada) + 1} de ${cfg.cada}` : "");
      limpar(blocos, Array.from({ length: cfg.cada }, (_, k) => h("i" + (k < feitos % cfg.cada ? ".feito" : k === feitos % cfg.cada && fase === "foco" ? ".agora" : ""))));
      document.title = rodando ? `${duracao(Math.max(0, restante))} · ${NOMES[fase]}` : tituloOriginal;
    }
    function alternar() {
      rodando = !rodando; comecou = true; ultimo = Date.now();
      if (rodando) tom(523, 523, 0.25, 0.06);
      pintarBotao(); desenhar();
    }
    function proxima(concluiu) {
      if (fase === "foco") {
        if (concluiu) { registrar("pomodoro", cfg.foco); toast(`Bloco de ${cfg.foco} min concluído. Levante, beba água, olhe longe.`); }
        feitos += 1;
        fase = feitos % cfg.cada === 0 ? "longa" : "pausa";
        // rodando, a pausa começa sozinha: é ela que garante o descanso
        if (!rodando) comecou = false;
      } else {
        fase = "foco";
        if (concluiu) toast("Pausa acabou. Espaço começa o próximo bloco.");
        rodando = false; comecou = false;
      }
      restante = total();
      pintarBotao(); desenhar();
    }
    function pular() { sino(600, 0.6); proxima(false); }
    function reiniciar() { rodando = false; comecou = false; restante = total(); pintarBotao(); desenhar(); }
    function montarPresets() {
      const iguais = (f, p) => cfg.foco === f && cfg.pausa === p;
      limpar(presets, h("span.rotulo", "Blocos"), [[25, 5], [50, 10], [90, 20]].map(([f, p]) =>
        h("span.chip.clicavel.num" + (iguais(f, p) ? ".sel" : ""), { on: { click: () => { Object.assign(cfg, { foco: f, pausa: p, longa: Math.min(30, p * 3) }); salvar(); } } }, `${f}/${p}`)),
        h("span.chip.clicavel" + (!ajuste.hidden ? ".sel" : ""), { on: { click: () => { ajuste.hidden = !ajuste.hidden; montarPresets(); } } }, icone("ajustar"), "ajustar"));
      const campo = (k, rotulo, min, max, passo) => h("div.passo", h("span.rotulo", rotulo),
        h("button.btn.peq", { on: { click: () => { cfg[k] = Math.max(min, cfg[k] - passo); salvar(); } } }, "−"),
        h("b.num", String(cfg[k])),
        h("button.btn.peq", { on: { click: () => { cfg[k] = Math.min(max, cfg[k] + passo); salvar(); } } }, "+"));
      limpar(ajuste, campo("foco", "Foco (min)", 5, 180, 5), campo("pausa", "Pausa", 1, 60, 1), campo("longa", "Pausa longa", 5, 60, 5), campo("cada", "Longa a cada", 2, 8, 1));
    }
    function salvar() {
      local.gravar("pomodoro", cfg);
      if (!rodando) { comecou = false; restante = total(); }
      montarPresets(); pintarBotao(); desenhar();
    }

    montarPresets(); pintarBotao(); desenhar();
    limpar(palco, h("div.resp", a, h("div.linha.resp-botoes", reiniciarBtn, btn, pularBtn, botaoSom()), presets, ajuste,
      h("p.foco-desc", "Blocos de foco total, celular longe. A pausa começa sozinha ao fim do bloco; a cada " + cfg.cada + " blocos, uma pausa longa. 90/20 acompanha o ciclo ultradiano; 25/5 é o clássico de Cirillo.")));
    const id = setInterval(() => {
      if (!vivo(a)) return clearInterval(id);
      if (!rodando) return;
      const agora = Date.now(); restante -= agora - ultimo; ultimo = agora;
      if (restante <= 0) { sino(fase === "foco" ? 880 : 520); proxima(true); }
      else desenhar();
    }, 250);
    return { parar() { clearInterval(id); document.title = tituloOriginal; }, alternar, reiniciar, pular };
  }

  // ---------------------------------------------------------- meditação
  function meditacao() {
    let min = local.ler("med-min", 10), restante = min * 60000, total = restante, rodando = false, ultimo = 0, comecou = false;
    const R = 160, C = 2 * Math.PI * R;
    const a = h("div.anel.pomo");
    a.innerHTML = `<svg viewBox="0 0 360 360"><circle cx="180" cy="180" r="${R}" fill="none" stroke="#1D2127" stroke-width="12"/><circle class="arco" cx="180" cy="180" r="${R}" fill="none" stroke="#7B95FF" stroke-width="12" stroke-linecap="round" stroke-dasharray="${C}"/></svg>`;
    const tempo = h("div.tempo.num");
    a.append(h("div.centro", h("div", h("div.rotulo", "Atenção na respiração"), tempo)));
    const btn = h("button.btn.prim.grande", { on: { click: () => alternar() } });
    const reiniciarBtn = h("button.btn.fantasma", { title: "Recomeçar (R)", on: { click: () => reiniciar() } }, icone("recomecar"), "Recomeçar");
    const duracoes = h("div.linha.resp-duracoes");
    function pintar() {
      limpar(btn, rodando ? [icone("pausa"), "Pausar"] : comecou ? [icone("jogar"), "Continuar"] : [icone("jogar"), "Começar"], h("span.tecla", "Espaço"));
      limpar(duracoes, h("span.rotulo", "Duração"), [5, 10, 15, 20].map((m) =>
        h("span.chip.clicavel.num" + (m === min ? ".sel" : ""), { on: { click: () => { min = m; local.gravar("med-min", m); reiniciar(); } } }, m + " min")));
    }
    function desenhar() {
      a.querySelector(".arco").setAttribute("stroke-dashoffset", (C * (1 - restante / total)).toFixed(2));
      tempo.textContent = duracao(restante);
      document.title = rodando ? `${duracao(restante)} · Meditação` : tituloOriginal;
    }
    function alternar() { rodando = !rodando; comecou = true; ultimo = Date.now(); if (rodando && restante === total) sino(440, 3); pintar(); desenhar(); }
    function reiniciar() { rodando = false; comecou = false; restante = total = min * 60000; pintar(); desenhar(); }
    pintar(); desenhar();
    limpar(palco, h("div.resp", a, h("div.linha.resp-botoes", reiniciarBtn, btn, botaoSom()), duracoes,
      h("p.foco-desc", "Sente-se, olhos fechados, atenção no ar entrando e saindo. A mente vai fugir: perceba e volte, sem julgamento. Voltar é o exercício (treino de atenção; Tang, Hölzel & Posner, 2015). Um sino abre e outro fecha.")));
    const id = setInterval(() => {
      if (!vivo(a)) return clearInterval(id);
      if (!rodando) return;
      const agora = Date.now(); restante -= agora - ultimo; ultimo = agora;
      if (restante <= 0) { restante = 0; rodando = false; sino(440, 4); registrar("meditacao", total / 60000); toast("Meditação concluída."); comecou = false; restante = total; pintar(); }
      desenhar();
    }, 250);
    return { parar() { clearInterval(id); document.title = tituloOriginal; }, alternar, reiniciar };
  }

  S.aoSair = () => { ctl.parar(); document.removeEventListener("keydown", tecla); document.title = tituloOriginal; };
  const pedida = params?.aba || local.ler("foco-aba", "pomodoro");
  trocar(opcoes.some(([v]) => v === pedida) ? pedida : "pomodoro");
  atualizarHoje();
}
