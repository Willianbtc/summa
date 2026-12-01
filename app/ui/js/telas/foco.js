// FOCO — pomodoro, respiração e meditação. Tudo local, sem distração.
import { api, h, icone, limpar, duracao, nativo, toast } from "../lib/base.js";
import { S } from "../app.js";

let audio;
function sino(freq = 660, dur = 1.6) {
  try {
    audio ||= new AudioContext();
    const o = audio.createOscillator(), g = audio.createGain();
    o.type = "sine"; o.frequency.value = freq;
    g.gain.setValueAtTime(0.0001, audio.currentTime);
    g.gain.exponentialRampToValueAtTime(0.25, audio.currentTime + 0.02);
    g.gain.exponentialRampToValueAtTime(0.0001, audio.currentTime + dur);
    o.connect(g).connect(audio.destination);
    o.start(); o.stop(audio.currentTime + dur);
  } catch { /* sem áudio */ }
}

const RESPIRACOES = {
  suspiro: { nome: "Suspiro cíclico", desc: "Duas inspirações pelo nariz (a 2ª curta, para encher o pulmão) e uma expiração longa pela boca. 5 minutos por dia melhoraram o humor mais que a meditação e acalmaram a respiração de repouso (Balban et al., 2023, Cell Reports Medicine).", fases: [["Inspire", 2.5, 0.85], ["Mais um pouco", 1, 1], ["Solte devagar", 6, 0.35]] },
  quadrada: { nome: "Respiração quadrada", desc: "4 s inspirando, 4 s segurando, 4 s soltando, 4 s segurando. Ritmo lento e regular; bom antes da prova.", fases: [["Inspire", 4, 1], ["Segure", 4, 1], ["Solte", 4, 0.35], ["Segure", 4, 0.35]] },
  "4-7-8": { nome: "4-7-8", desc: "Inspire 4 s, segure 7 s, solte 8 s. Expiração longa ativa o freio do coração (vago); bom para dormir na véspera.", fases: [["Inspire", 4, 1], ["Segure", 7, 1], ["Solte", 8, 0.35]] },
};

export async function render(el) {
  const palco = h("div.foco-palco");
  const abas = h("div.linha", { style: { justifyContent: "center", gap: "8px" } });
  el.append(abas, palco);
  const opcoes = [["pomodoro", "Pomodoro"], ["respiracao", "Respiração"], ["meditacao", "Meditação"]];
  let atual = "pomodoro", parar = () => {};
  function trocar(k) {
    parar(); atual = k;
    limpar(abas, opcoes.map(([v, t]) => h("button.btn" + (v === atual ? ".prim" : ""), { on: { click: () => trocar(v) } }, t)),
      h("button.btn.fantasma", { on: { click: () => nativo.telaCheia() } }, icone("cheia"), "Tela cheia"));
    parar = { pomodoro, respiracao, meditacao }[k]();
  }

  function anel(fracao, cor = "#D9A441") {
    const r = 150, c = 2 * Math.PI * r;
    return `<svg viewBox="0 0 340 340"><circle cx="170" cy="170" r="${r}" fill="none" stroke="#1D2127" stroke-width="10"/><circle cx="170" cy="170" r="${r}" fill="none" stroke="${cor}" stroke-width="10" stroke-linecap="round" stroke-dasharray="${c}" stroke-dashoffset="${c * (1 - fracao)}"/></svg>`;
  }

  function pomodoro() {
    const cfg = { foco: 25, pausa: 5 };
    let fase = "foco", restante = cfg.foco * 60000, rodando = false, ultimo = 0, ciclos = 0;
    const a = h("div.anel"), tempo = h("div.tempo.num"), rot = h("div.rotulo");
    a.innerHTML = anel(1);
    a.append(h("div.centro", h("div", tempo, rot)));
    const btn = h("button.btn.prim.grande", { on: { click: () => { rodando = !rodando; ultimo = Date.now(); btn.textContent = rodando ? "Pausar" : "Continuar"; } } }, "Começar");
    const presets = h("div.linha", { style: { justifyContent: "center" } }, [[25, 5], [50, 10], [90, 20]].map(([f, p]) => h("button.btn.peq", { on: { click: () => { cfg.foco = f; cfg.pausa = p; fase = "foco"; restante = f * 60000; rodando = false; btn.textContent = "Começar"; } } }, `${f}/${p}`)));
    limpar(palco, h("div.col", { style: { alignItems: "center", gap: "22px" } }, a, h("div.linha", btn), presets,
      h("p.mudo", { style: { maxWidth: "520px", textAlign: "center" } }, "Blocos de foco total com pausa curta. Na pausa: levante, beba água, olhe longe. 90/20 acompanha o ciclo ultradiano; 25/5 é o clássico de Cirillo.")));
    const id = setInterval(() => {
      if (!document.body.contains(a)) return clearInterval(id);
      if (rodando) { const agora = Date.now(); restante -= agora - ultimo; ultimo = agora; }
      if (restante <= 0) {
        sino(fase === "foco" ? 880 : 520);
        if (fase === "foco") { ciclos++; api("registrar_foco", { usuario: S.usuario.id, tipo: "pomodoro", minutos: cfg.foco }).catch(() => {}); toast("Bloco de foco concluído. Pausa."); }
        fase = fase === "foco" ? "pausa" : "foco";
        restante = cfg[fase] * 60000;
      }
      tempo.textContent = duracao(restante);
      rot.textContent = (fase === "foco" ? "FOCO" : "PAUSA") + (ciclos ? ` · ${ciclos} bloco${ciclos > 1 ? "s" : ""}` : "");
      const total = cfg[fase] * 60000;
      a.querySelector("svg").replaceWith(document.createRange().createContextualFragment(anel(restante / total, fase === "foco" ? "#D9A441" : "#3DBE84")));
    }, 250);
    return () => clearInterval(id);
  }

  function respiracao() {
    let tipo = "suspiro", rodando = false, inicio = 0, timer, relogio;
    const bolha = h("div.bolha", h("div", { style: { textAlign: "center" } }, h("div.kpi.p"), h("div.mudo.num")));
    const desc = h("p.mudo", { style: { maxWidth: "560px", textAlign: "center" } });
    const tipos = h("div.linha", { style: { justifyContent: "center" } });
    const btn = h("button.btn.prim.grande", { on: { click: () => {
      rodando = !rodando; btn.textContent = rodando ? "Parar" : "Começar";
      if (rodando) {
        inicio = Date.now(); mostrarTempo(); passo(0);
        relogio = setInterval(() => { if (!document.body.contains(bolha)) return clearInterval(relogio); mostrarTempo(); }, 250);
      } else {
        desligarTimers(); mostrarTempo(); // congela no tempo final
        bolha.style.transform = "scale(.6)";
        api("registrar_foco", { usuario: S.usuario.id, tipo: "respiracao", minutos: (Date.now() - inicio) / 60000 }).catch(() => {});
      }
    } } }, "Começar");
    function montar() {
      limpar(tipos, Object.entries(RESPIRACOES).map(([k, v]) => h("button.btn.peq" + (k === tipo ? ".prim" : ""), { on: { click: () => { tipo = k; montar(); } } }, v.nome)));
      desc.textContent = RESPIRACOES[tipo].desc;
    }
    // O relógio tem contador próprio (a cada 250 ms), separado das fases: anda segundo a segundo,
    // não só quando a bolha troca de fase.
    function mostrarTempo() {
      bolha.querySelector(".mudo").textContent = duracao(Date.now() - inicio);
    }
    function desligarTimers() { clearTimeout(timer); clearInterval(relogio); }
    function passo(i) {
      if (!rodando || !document.body.contains(bolha)) return;
      const fases = RESPIRACOES[tipo].fases, [nome, seg, esc] = fases[i % fases.length];
      bolha.style.transitionDuration = seg + "s";
      bolha.style.transform = `scale(${esc})`;
      bolha.querySelector(".kpi").textContent = nome;
      timer = setTimeout(() => passo(i + 1), seg * 1000);
    }
    bolha.style.transform = "scale(.6)";
    montar();
    limpar(palco, h("div.col", { style: { alignItems: "center", gap: "22px" } }, tipos, bolha, btn, desc));
    return () => { rodando = false; desligarTimers(); };
  }

  function meditacao() {
    let restante = 10 * 60000, rodando = false, ultimo = 0, total = restante;
    const tempo = h("div.tempo.num"), a = h("div.anel");
    a.innerHTML = anel(1, "#7B95FF");
    a.append(h("div.centro", h("div", tempo, h("div.rotulo", "ATENÇÃO NA RESPIRAÇÃO"))));
    const btn = h("button.btn.prim.grande", { on: { click: () => { rodando = !rodando; ultimo = Date.now(); btn.textContent = rodando ? "Pausar" : "Continuar"; if (rodando) sino(440, 3); } } }, "Começar");
    limpar(palco, h("div.col", { style: { alignItems: "center", gap: "22px" } }, a,
      h("div.linha", { style: { justifyContent: "center" } }, [5, 10, 20].map((m) => h("button.btn.peq", { on: { click: () => { restante = total = m * 60000; rodando = false; btn.textContent = "Começar"; } } }, m + " min"))), btn,
      h("p.mudo", { style: { maxWidth: "560px", textAlign: "center" } }, "Sente-se, olhos fechados, atenção no ar entrando e saindo. A mente vai fugir: perceba e volte, sem julgamento. Voltar é o exercício (treino de atenção; Tang, Hölzel & Posner, 2015).")));
    const id = setInterval(() => {
      if (!document.body.contains(a)) return clearInterval(id);
      if (rodando) { const agora = Date.now(); restante -= agora - ultimo; ultimo = agora; }
      if (restante <= 0 && rodando) { rodando = false; sino(440, 4); btn.textContent = "Começar"; api("registrar_foco", { usuario: S.usuario.id, tipo: "meditacao", minutos: total / 60000 }).catch(() => {}); restante = total; }
      tempo.textContent = duracao(restante);
      a.querySelector("svg").replaceWith(document.createRange().createContextualFragment(anel(restante / total, "#7B95FF")));
    }, 250);
    return () => clearInterval(id);
  }

  trocar("pomodoro");
}
