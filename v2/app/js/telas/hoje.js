// Hoje: onde você está (pontos na prova, com a faixa honesta), o que isso significa (chance de
// cada desfecho) e UM botão. O tutor já decidiu o resto.

import { h, limpar, icone, num, chance, pct, data, dataCurta, diaParaMs, prefs } from "../ui/base.js";
import { barraDesfechos, barrinha, COR } from "../ui/graficos.js";
import { loja, exame, ctx, ritmoDiario } from "../loja.js";
import { planoDoDia, assuntoDoItem } from "../motor/tutor.js";
import { sequencia, simuladoAberto } from "../motor/replay.js";
import { DIA, diaLocal } from "../motor/num.js";
import { ir } from "../app.js";

export default function telaHoje(raiz) {
  const desenhar = () => {
    const ex = exame();
    if (!ex) return ir("#/inicio");
    const c = ctx();
    const pl = planoDoDia(c);
    const prev = loja.previsao;
    const s = loja.s;
    const nResp = s.respostas.length;
    // a incerteza honesta conta as respostas DESTE edital (as outras ajudam só pela habilidade geral)
    const nEdital = s.respostas.reduce((n, r) => { const q = loja.conteudo.catalogo[r.i]; return n + (q && assuntoDoItem(ex, q) ? 1 : 0); }, 0);
    const aberto = simuladoAberto(s);

    // ---------------------------------------------------------- cabeçalho
    const quando = pl.dias == null ? "" : pl.dias === 0 ? "prova hoje" : pl.dias === 1 ? "prova amanhã" : `faltam ${pl.dias} dias`;
    const cabeca = h("div.cabeca",
      h("div", h("h1", ex.curto || ex.nome),
        h("div.sub", `${pl.nomeFase} · ${quando}${pl.ficticia ? " (data fictícia)" : ` · ${data(pl.dataProva)}`}`)),
      h("div.linha", sequencia(s, Date.now()) >= 2 ? h("span.etiqueta", `${sequencia(s, Date.now())} dias seguidos`) : null));

    // ---------------------------------------------------------- placar
    let placar;
    if (!prev) {
      placar = h("div.cartao", h("div.linha", h("div.girando"), h("span.mudo", "Calculando a previsão (milhares de provas simuladas pelo edital)…")));
    } else {
      const p = prev.hoje;
      const m = p.meta;
      const max = p.max;
      const pos = (v) => `${Math.max(0, Math.min(100, (v / max) * 100))}%`;
      const regua = h("div.regua",
        h("div.trilha"),
        h("div.banda", { style: { left: pos(p.quantis.p10), width: `calc(${pos(p.quantis.p90)} - ${pos(p.quantis.p10)})` } }),
        [["corte", p.corte, COR.class], ["1º", p.primeiro, COR.primeiro]].map(([n, v, cor]) =>
          h("div.marco", { style: { left: pos(v), background: cor } }, h("span", { style: { color: cor } }, `${n} ${num(v)}`))),
        h("div.ponto", { style: { left: pos(p.esperado) } }));
      const ontem = variacaoOntem(s);
      const esquerda = h("div",
        h("div.mudo.pequeno", "Se a prova fosse hoje"),
        h("div.numero-grande", h("span.v", num(p.esperado, p.esperado < 100 ? 1 : 0)), h("span.de", `de ${num(max)}`),
          h("span.faixa", `entre ${num(p.quantis.p10)} e ${num(p.quantis.p90)}`)),
        regua,
        ontem ? h("div.pequeno.texto-2", { style: { marginTop: "18px" } }, ontem) : h("div", { style: { height: "18px" } }));
      const direita = h("div",
        h("div.mudo.pequeno", "Chance de passar no corte"),
        h("div.chance-classificar", { style: { margin: "4px 0 10px" } }, chance(p.pClass)),
        barraDesfechos(p));
      placar = h("div.cartao", h("div.placar", esquerda, direita));
      if (prev.dia && pl.dias > 0) {
        const d = prev.dia;
        placar.append(h("hr.sep"), h("div.linha.entre",
          h("div.pequeno.texto-2", `No dia da prova, fazendo ${num(prev.ritmo.porDia)} questões por dia${prev.ritmo.medido ? " (seu ritmo das últimas 2 semanas)" : " (a meta)"}:`),
          h("div.linha", h("span.num", { style: { fontSize: "1.15rem", fontWeight: 600 } }, `${num(d.esperado, 1)} pontos`),
            h("span.etiqueta", `corte ${chance(d.pClass)}`), d.p1 >= 0.005 ? h("span.etiqueta.ouro", `1º ${chance(d.p1)}`) : null)));
      }
      if (nEdital < 40) {
        placar.append(h("div.aviso-honesto", { style: { marginTop: "14px" } }, icone("info"),
          h("div", nResp === 0
            ? "Ainda não há nenhuma resposta sua: este é o ponto de partida de um candidato típico. A faixa encolhe a cada bloco."
            : nEdital === 0
              ? `Nenhuma resposta ainda nas matérias deste edital: o número vem da sua habilidade geral (${nResp} ${nResp === 1 ? "resposta" : "respostas"} de outros editais) e de um candidato típico. A faixa encolhe a cada bloco.`
              : `Com ${nEdital} ${nEdital === 1 ? "resposta" : "respostas"} deste edital, a faixa ainda é larga. Ela encolhe a cada bloco; o número só fica firme perto de 150 respostas espalhadas pelo edital.`)));
      }
    }

    // ---------------------------------------------------------- o botão
    const top = pl.top[0];
    const minBloco = pl.top.length ? pl.bloco * (pl.top.reduce((a, x) => a + x.minQ, 0) / pl.top.length) : pl.bloco * 2;
    const botao = h("button.botao-treinar", { on: { click: () => ir(aberto ? `#/simulado/${aberto.def.sim}` : "#/treino") } },
      icone(aberto ? "prova" : "jogar"),
      h("div", h("b", aberto ? "Continuar o simulado" : "Treinar"),
        h("small", aberto ? `${aberto.def.titulo || "Simulado"} em andamento` : `Bloco de ${pl.bloco} questões · cerca de ${Math.round(minBloco / 5) * 5 || 5} min`)),
      h("span.tecla", "Enter"));
    const motivo = !aberto && top ? h("div.motivo", icone("alvo"),
      h("span", `Começa por ${top.A.nome} (${top.D.nome}): é onde um minuto de estudo rende mais pontos agora.`, pl.pendencias ? ` ${pl.pendencias} pendência${pl.pendencias > 1 ? "s" : ""} de erro entra${pl.pendencias > 1 ? "m" : ""} no meio do bloco.` : "")) : null;

    // ---------------------------------------------------------- o dia
    const metaTxt = pl.meta ? `${pl.feitas} de ${pl.meta}` : `${pl.feitas}`;
    const dia = h("div.progresso-dia",
      h("div.bloco", h("div.v.num", metaTxt), h("div.r", pl.meta ? "questões hoje (meta)" : "questões hoje (véspera: descanse)"),
        pl.meta ? barrinha(pl.feitas / pl.meta, { cor: pl.feitas >= pl.meta ? COR.imed : COR.linha }) : null),
      h("div.bloco", h("div.v.num", pl.feitas ? pct(pl.certas / pl.feitas) : "–"), h("div.r", "acerto hoje")),
      h("div.bloco", h("div.v.num", String(pl.pendencias)), h("div.r", "pendências para hoje")),
      h("div.bloco", h("div.v.num", num(nResp)), h("div.r", "respostas no total")));

    // ---------------------------------------------------------- sugestões
    const cartoes = [];
    if (pl.simulado && !aberto) {
      cartoes.push(h("div.cartao.fino", h("div.linha.entre",
        h("div", h("b", pl.simulado.tipo === "mini" ? "Hora de um mini simulado" : "Hora de um simulado completo"), h("div.mudo.pequeno", pl.simulado.motivo)),
        h("button.botao", { on: { click: () => ir("#/simulado") } }, icone("prova"), "Fazer"))));
    }
    if (pl.redacao) {
      cartoes.push(h("div.cartao.fino", h("div.linha.entre",
        h("div", h("b", "Redação da semana"), h("div.mudo.pequeno", pl.redacao.motivo + " A IA propõe o tema e corrige; a nota volta para a previsão.")),
        h("button.botao", { on: { click: () => ir("#/ajustes?redacao=1") } }, icone("caneta"), "Escrever"))));
    }
    // os dados vivem só neste aparelho: lembra do backup a cada 2 semanas de uso (a partir de 60 respostas)
    const ultimoBackup = prefs.ler(`backup:${loja.perfil?.id}`, null);
    if (nResp >= 60 && (!ultimoBackup || Date.now() - ultimoBackup > 14 * DIA)) {
      cartoes.push(h("div.cartao.fino", h("div.linha.entre",
        h("div", h("b", "Backup"), h("div.mudo.pequeno", `${num(nResp)} respostas existem só neste aparelho${ultimoBackup ? `; o último backup é de ${data(ultimoBackup)}` : ""}. Um arquivo guarda tudo (e leva para o celular).`)),
        h("button.botao", { on: { click: () => ir("#/ajustes?backup=1") } }, icone("baixar"), "Fazer backup"))));
    }

    // ---------------------------------------------------------- por quê
    const porque = pl.top.length ? h("div.cartao",
      h("h2", "Onde estão os seus pontos agora"),
      h("div.lista-assuntos", pl.top.map((x) => h("div.it",
        h("span.n", x.A.nome),
        h("span.num.pequeno.texto-2", `chance ${pct(x.p)}`),
        h("span.m", `${x.D.nome} · ${num(x.A.esperadas, 1)} questões esperadas na prova · ${x.n < 0.05 ? "ainda não treinado" : `treino recente: ${(k => `${k} ${k === 1 ? "questão" : "questões"}`)(Math.max(1, Math.round(x.n)))}`}`),
        h("div", { style: { gridColumn: "1 / -1" } }, barrinha(x.p, { cor: COR.linha }))))),
      h("p.mudo.minimo", { style: { marginTop: "10px", marginBottom: 0 } },
        "Ordem do tutor: pontos que a questão tende a render na prova por minuto de estudo, com mais peso onde você está perto de um mínimo eliminatório ou do corte.")) : null;

    limpar(raiz, h("div.pagina.hoje", cabeca, placar, h("div.cartao.acao", botao, motivo, dia), cartoes, porque,
      ex.spec.aviso ? h("p.mudo.minimo", { style: { marginTop: "16px" } }, ex.spec.aviso) : null));
  };

  const tecla = (e) => {
    if (e.key === "Enter" && !e.target.closest("input, textarea, button, select, .modal")) { e.preventDefault(); raiz.querySelector(".botao-treinar")?.click(); }
  };
  document.addEventListener("keydown", tecla);
  desenhar();
  return { atualizar: desenhar, sair: () => document.removeEventListener("keydown", tecla) };
}

function variacaoOntem(s) {
  const hoje = diaLocal(Date.now());
  const dias = [...s.dias.entries()].filter(([, x]) => x.esperado != null).sort((a, b) => a[0] - b[0]);
  if (dias.length < 2) return null;
  const [dU, u] = dias[dias.length - 1];
  const [dA, a] = dias[dias.length - 2];
  if (dU !== hoje) return null;
  const dif = u.esperado - a.esperado;
  if (Math.abs(dif) < 0.05) return null;
  const quando = dA === diaLocal(Date.now() - DIA) ? "ontem" : dataCurta(diaParaMs(dA));
  return `${dif > 0 ? "+" : "−"}${num(Math.abs(dif), 1)} ponto${Math.abs(dif) >= 1.95 ? "s" : ""} esperado${Math.abs(dif) >= 1.95 ? "s" : ""} desde ${quando} (pela medida, sem sorteio).`;
}
