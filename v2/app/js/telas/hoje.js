// Hoje: a sua posição na disputa. Pontos na prova (com a faixa honesta), a zona em que você está
// (abaixo do corte, classificado, vagas imediatas, 1º lugar), quanto falta para o próximo degrau,
// a chance de cada desfecho e UM botão. O tutor já decidiu o resto.

import { h, limpar, icone, num, chance, pct, data, dataCurta, diaParaMs, prefs } from "../ui/base.js";
import { barraDesfechos, barrinha, COR } from "../ui/graficos.js";
import { ZONAS, zonaDe, chipZona, pista, fraseDistancia, contar, recordeHoje, diasAtivos } from "../ui/disputa.js";
import { loja, exame, ctx } from "../loja.js";
import { planoDoDia, assuntoDoItem } from "../motor/tutor.js";
import { simuladoAberto } from "../motor/replay.js";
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
    const t = Date.now();
    const nResp = s.respostas.length;
    // a incerteza honesta conta as respostas DESTE edital (as outras ajudam só pela habilidade geral)
    const nEdital = s.respostas.reduce((n, r) => { const q = loja.conteudo.catalogo[r.i]; return n + (q && assuntoDoItem(ex, q) ? 1 : 0); }, 0);
    const aberto = simuladoAberto(s);
    const ptsQ = ex.max / Math.max(1, ex.total); // uma questão certa vale isto, em média

    // ---------------------------------------------------------- cabeçalho
    const ativos = diasAtivos(s, t, 14);
    const cabeca = h("div.cabeca",
      h("div", h("div.rotulo-topo", pl.nomeFase), h("h1", ex.curto || ex.nome),
        h("div.sub", [pl.ficticia ? "data da prova fictícia (troque em Ajustes)" : `prova em ${data(pl.dataProva)}`,
          ativos ? `treinou em ${ativos} dos últimos 14 dias` : null].filter(Boolean).join(" · "))),
      pl.dias != null ? h("div.contagem-regressiva", { title: pl.ficticia ? "data fictícia" : data(pl.dataProva) },
        h("b", pl.dias === 0 ? "Hoje" : num(pl.dias)), h("span", pl.dias === 0 ? "é a prova" : pl.dias === 1 ? "dia para a prova" : "dias para a prova")) : null);

    // ---------------------------------------------------------- placar da disputa
    let placar;
    if (!prev) {
      placar = h("div.cartao.disputa", h("div.linha", h("div.girando"), h("span.mudo", "Calculando a sua posição (milhares de provas sorteadas pelo edital)…")));
    } else {
      const p = prev.hoje;
      // a zona é a da nota (objetiva) na pista; o risco de eliminação vem à parte, com o motivo
      const z = zonaDe(p.esperado, p);
      const v = contar(h("span.v"), `hoje:${ex.id}`, p.esperado, p.esperado < 100 ? 1 : 0);
      const varia = variacaoOntem(s);
      const esquerda = h("div.lado",
        h("div.cima", h("div.rotulo-topo", "Se a prova fosse hoje"),
          h("div.linha", { style: { gap: "6px" } }, recordeHoje(s, diaLocal(t)) ? h("span.selo-recorde", { title: "Maior nota esperada que você já teve (pela medida)" }, icone("trofeu"), "Recorde pessoal") : null, chipZona(z))),
        h("div.numero-grande", v, h("span.de", `de ${num(p.max)} pontos`)),
        pista(p, { voce: p.esperado, max: p.max, faixa: [p.quantis.p10, p.quantis.p90], zona: z }),
        p.pElim >= 0.2 ? h("div.distancia", { style: { "--z": ZONAS.elim.tinta } },
          h("span", "Risco de eliminação: ", h("b", chance(p.pElim)), p.elimPor[0] ? ` · ${p.elimPor[0].motivo}` : ""),
          p.redacao && !p.redacao.medida && /reda/i.test(p.elimPor[0]?.motivo || "")
            ? h("span.q", "Sem redação corrigida, vale a média típica: escreva uma e este número passa a ser seu.") : null) : null,
        fraseDistancia(p.esperado, p, ptsQ),
        varia ? h("div.variacao", h("b", { class: varia.dif > 0 ? "certo" : "errado" }, `${varia.dif > 0 ? "+" : "−"}${num(Math.abs(varia.dif), 1)}`),
          ` ${Math.abs(varia.dif) >= 1.95 ? "pontos esperados" : "ponto esperado"} desde ${varia.quando} (pela medida, sem sorteio)`) : null);
      const direita = h("div.lado",
        h("div.rotulo-topo", "Chance de passar no corte"),
        h("div.chance-classificar", { style: { color: ZONAS.class.tinta, marginTop: "8px" } }, chance(p.pClass)),
        barraDesfechos(p),
        h("div.mudo.minimo", { style: { marginTop: "8px" } }, `Em ${num(p.n)} provas sorteadas pelo edital, com a sua incerteza.`));
      placar = h("div.cartao.disputa", { style: { "--z": ZONAS[z].tinta } }, h("div.placar", esquerda, direita));
      if (prev.dia && pl.dias > 0) {
        const d = prev.dia;
        placar.append(h("hr.sep"), h("div.projecao",
          h("div", h("div.rotulo-topo", "No dia da prova"),
            h("div.pequeno.texto-2", { style: { marginTop: "4px" } }, `mantendo ${num(prev.ritmo.porDia)} questões por dia${prev.ritmo.medido ? " (o seu ritmo das últimas 2 semanas)" : " (a meta)"}`)),
          h("div.linha", h("span.v", `${num(d.esperado, 1)} pontos`), chipZona(zonaDe(d.esperado, d)),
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
      h("span", `Começa por ${top.A.nome} (${top.D.nome}): é onde um minuto de estudo rende mais pontos agora.`,
        pl.pendencias ? ` ${pl.pendencias} pendência${pl.pendencias > 1 ? "s" : ""} de erro entra${pl.pendencias > 1 ? "m" : ""} no meio do bloco.` : "")) : null;

    // ---------------------------------------------------------- o dia
    const tiras = h("div.tiras",
      h("div.tira", h("div.v", pl.meta ? `${pl.feitas}/${pl.meta}` : String(pl.feitas)), h("div.r", pl.meta ? "questões hoje (meta)" : "questões hoje (véspera: descanse)"),
        pl.meta ? barrinha(pl.feitas / pl.meta, { cor: pl.feitas >= pl.meta ? COR.imed : COR.linha }) : null),
      h("div.tira", h("div.v", pl.feitas ? pct(pl.certas / pl.feitas) : "–"), h("div.r", "acerto hoje")),
      h("div.tira", h("div.v", String(pl.pendencias)), h("div.r", "pendências para hoje")),
      h("div.tira", h("div.v", num(nResp)), h("div.r", "respostas no total")));
    const dormindo = pl.pendDormindo ? h("div.nota-dormindo", icone("info"),
      `${pl.pendDormindo} ${pl.pendDormindo === 1 ? "pendência de outro concurso espera" : "pendências de outros concursos esperam"} você voltar a ${pl.pendDormindo === 1 ? "ele" : "eles"}; aqui o treino é só deste.`) : null;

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
    if (nResp >= 60 && (!ultimoBackup || t - ultimoBackup > 14 * DIA)) {
      cartoes.push(h("div.cartao.fino", h("div.linha.entre",
        h("div", h("b", "Backup"), h("div.mudo.pequeno", `${num(nResp)} respostas existem só neste aparelho${ultimoBackup ? `; o último backup é de ${data(ultimoBackup)}` : ""}. Um arquivo guarda tudo (e leva para o celular).`)),
        h("button.botao", { on: { click: () => ir("#/ajustes?backup=1") } }, icone("baixar"), "Fazer backup"))));
    }

    // ---------------------------------------------------------- por quê
    const porque = pl.top.length ? h("div.cartao",
      h("h2", icone("degraus"), "Onde estão os seus pontos agora"),
      h("div.lista-assuntos", pl.top.map((x, i) => h("div.it",
        h("span.pos", String(i + 1)),
        h("span.n", x.A.nome),
        h("span.num.pequeno.texto-2", `chance ${pct(x.p)}`),
        h("span.m", `${x.D.nome} · ${num(x.A.esperadas, 1)} questões esperadas na prova · ${treinoRecente(x.n)}`),
        barrinha(x.p, { cor: COR.linha })))),
      h("p.mudo.minimo", { style: { marginTop: "12px", marginBottom: 0 } },
        "Ordem do tutor: pontos que a questão tende a render na prova por minuto de estudo, com mais peso onde você está perto de um mínimo eliminatório ou do corte.")) : null;

    limpar(raiz, h("div.pagina.hoje", cabeca, placar, h("div.cartao.acao", botao, motivo, tiras, dormindo), cartoes, porque,
      ex.spec.aviso ? h("p.mudo.minimo", { style: { marginTop: "16px" } }, ex.spec.aviso) : null));
  };

  const tecla = (e) => {
    if (e.key === "Enter" && !e.target.closest("input, textarea, button, select, .modal")) { e.preventDefault(); raiz.querySelector(".botao-treinar")?.click(); }
  };
  document.addEventListener("keydown", tecla);
  desenhar();
  return { atualizar: desenhar, sair: () => document.removeEventListener("keydown", tecla) };
}

function treinoRecente(n) {
  if (n < 0.05) return "ainda não treinado";
  const k = Math.max(1, Math.round(n));
  return `treino recente: ${k} ${k === 1 ? "questão" : "questões"}`;
}

/** Variação da nota esperada (medida, sem sorteio) de hoje contra o último dia antes dele. */
function variacaoOntem(s) {
  const hoje = diaLocal(Date.now());
  const dias = [...s.dias.entries()].filter(([, x]) => x.esperado != null).sort((a, b) => a[0] - b[0]);
  if (dias.length < 2) return null;
  const [dU, u] = dias[dias.length - 1];
  const [dA, a] = dias[dias.length - 2];
  if (dU !== hoje) return null;
  const dif = u.esperado - a.esperado;
  if (Math.abs(dif) < 0.05) return null;
  return { dif, quando: dA === diaLocal(Date.now() - DIA) ? "ontem" : dataCurta(diaParaMs(dA)) };
}
