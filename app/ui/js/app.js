// Casca do Summa: estado global, navegação, barra lateral, topo e a pasta de entrada.
import { api, h, limpar, icone, local, erro, toast, nativo, num, modal } from "./lib/base.js";
import { emblema } from "./lib/graficos.js";
import * as relogio from "./lib/relogio.js";

export const S = {
  estado: null,     // pasta, usuários, concursos, estatísticas
  usuario: null,    // objeto do usuário atual
  concurso: null,   // id do concurso ativo
  painel: null,     // último painel calculado
  tela: null,
};

const TELAS = {
  painel: { nome: "Painel", icone: "painel", mod: () => import("./telas/painel.js") },
  jogar: { nome: "Jogar", icone: "jogar", mod: () => import("./telas/jogar.js") },
  revisao: { nome: "Revisão", icone: "revisao", mod: () => import("./telas/revisao.js") },
  banco: { nome: "Banco de questões", icone: "banco", mod: () => import("./telas/banco.js") },
  ranqueado: { nome: "Ranqueado", icone: "ranqueado", mod: () => import("./telas/ranqueado.js") },
  historico: { nome: "Histórico", icone: "prova", mod: () => import("./telas/historico.js") },
  aulas: { nome: "Aulas", icone: "livro", mod: () => import("./telas/aulas.js") },
  foco: { nome: "Foco", icone: "foco", mod: () => import("./telas/foco.js") },
  estatisticas: { nome: "Estatísticas", icone: "grafico", mod: () => import("./telas/estatisticas.js") },
  ia: { nome: "IA e pasta", icone: "ia", mod: () => import("./telas/ia.js") },
  config: { nome: "Configurações", icone: "config", mod: () => import("./telas/config.js") },
  sessao: { nome: "Sessão", oculta: true, cheia: true, mod: () => import("./telas/sessao.js") },
  resultado: { nome: "Resultado", oculta: true, mod: () => import("./telas/resultado.js") },
  concursos: { nome: "Concursos", oculta: true, mod: () => import("./telas/concursos.js") },
};

const raiz = document.getElementById("app");
let conteudo, titulo, topoDir, lateral;

export async function recarregarEstado() {
  S.estado = await api("estado");
  return S.estado;
}

/** Navega para uma tela. */
export async function ir(tela, params = {}) {
  const def = TELAS[tela];
  if (!def) return;
  // a tela que sai pode ter relógio ou registro pendente (Foco): ela arruma antes de sumir
  try { S.aoSair?.(); } catch { /* nada a arrumar */ }
  S.aoSair = null;
  S.tela = tela;
  for (const b of lateral.querySelectorAll(".nav")) b.classList.toggle("ativo", b.dataset.tela === tela);
  document.querySelector(".casca").classList.toggle("modo-sessao", !!def.cheia);
  titulo.textContent = def.nome;
  conteudo.className = "conteudo" + (def.cheia ? " cheio" : "");
  limpar(conteudo, h("div.vazio", "Carregando…"));
  try {
    const m = await def.mod();
    limpar(conteudo);
    await m.render(conteudo, params);
  } catch (e) {
    limpar(conteudo, h("div.erro-caixa", String(e?.message || e)));
    erro(e);
  }
}

/** Troca o concurso ativo do usuário e vai para `destino` (padrão: a tela atual). */
export async function trocarConcurso(id, destino = null) {
  S.concurso = id;
  local.gravar("concurso:" + S.usuario.id, id);
  await api("definir_concurso", { usuario: S.usuario.id, concurso: id });
  S.painel = null;
  atualizarTopo();
  // sessão e resultado são de uma partida (de um concurso): trocar de concurso volta ao painel
  ir(destino || (["sessao", "resultado"].includes(S.tela) ? "painel" : S.tela || "painel"));
}

/** Atualiza o chip de rating e a contagem do topo. */
export async function atualizarTopo() {
  limpar(topoDir);
  if (!S.usuario) return;
  const concursos = S.estado?.concursos || [];
  const sel = h("select.seletor-concurso", { on: { change: (e) => trocarConcurso(e.target.value).catch(erro) } },
    concursos.map((c) => h("option", { value: c.id, selected: c.id === S.concurso }, c.curto || c.nome || c.id)));
  topoDir.append(sel);
  if (concursos.length > 1) topoDir.append(h("button.btn.fantasma.peq", { title: "Qual concurso? Comparar os concursos com a sua medida", on: { click: () => ir("concursos") } }, icone("grafico"), "Comparar"));
  if (!S.concurso) return;
  try {
    const r = await api("rating", { usuario: S.usuario.id, concurso: S.concurso });
    const c = concursos.find((x) => x.id === S.concurso);
    if (c?.data_prova) {
      const dias = Math.ceil((new Date(c.data_prova + "T08:00:00") - Date.now()) / 86400000);
      if (dias >= 0) topoDir.append(h("div.contagem", { title: "Dias até a prova (data oficial)" }, h("span", "D−"), h("b", String(dias)), h("span", new Date(c.data_prova + "T12:00:00").toLocaleDateString("pt-BR"))));
    }
    topoDir.append(h("div.rating-chip", { title: "Seu rating ranqueado neste concurso", on: { click: () => ir("ranqueado") } },
      emblema(r.faixa.nivel, 28, r.provisorio), h("b.num", num(r.r)), h("span", r.provisorio ? "em classificação" : r.faixa.rotulo)));
  } catch (e) { /* concurso sem spec válida */ }
  topoDir.append(h("button.btn.fantasma.peq", { title: "Tela cheia (F11)", on: { click: () => nativo.telaCheia() } }, icone("cheia")));
}

function montarCasca() {
  lateral = h("nav.lateral",
    h("a.logo", { on: { click: () => ir("painel") } }, h("img", { src: "img/summa-logo.svg", alt: "Summa" })),
    Object.entries(TELAS).filter(([, d]) => !d.oculta).map(([k, d]) =>
      h("button.nav", { "data-tela": k, on: { click: () => ir(k) } }, icone(d.icone), d.nome)),
    h("div.espaco"),
    h("button.nav.nav-paleta", { title: "Paleta de comandos", on: { click: () => abrirPaleta() } }, icone("filtro"), "Comandos", h("span.tecla", "Ctrl K")),
    h("div.perfil-chip", { title: "Trocar de usuário", on: { click: () => telaPerfis() } },
      h("div.avatar", { style: { background: S.usuario.cor || "#D9A441" } }, (S.usuario.nome[0] || "?").toUpperCase()),
      h("div", { style: { minWidth: 0 } }, h("div", { style: { fontWeight: 600 } }, S.usuario.nome), h("div.mudo", { style: { fontSize: "12px" } }, "trocar usuário"))));
  titulo = h("div.titulo-tela");
  topoDir = h("div.linha");
  conteudo = h("main.conteudo");
  limpar(raiz, h("div.casca", lateral, h("div.principal", h("header.topo", titulo, relogio.chip(() => ir("foco", { aba: "pomodoro" })), h("div.espaco"), topoDir), conteudo)));
}

// ---------------- início: pasta, perfis ----------------
async function telaPasta() {
  const st = S.estado;
  const campo = h("input", { type: "text", value: st.pasta_padrao, style: { width: "100%" } });
  limpar(raiz, h("div.boas-vindas", h("div.caixa",
    h("img.logo-grande", { src: "img/summa-simbolo.svg", alt: "" }),
    h("h1", "Bem-vindo ao Summa"),
    h("p", "Primeiro, a ", h("b", "pasta do atleta"), ": onde ficam suas respostas, as questões e tudo o que a sua IA criar. Pode ser qualquer pasta (dá para mudar depois). Pasta nova já recebe o banco de questões e as aulas que vêm com o Summa."),
    h("div.linha", { style: { margin: "22px 0 10px" } }, campo,
      h("button.btn", { on: { click: async () => { const p = await nativo.escolherPasta(); if (p) campo.value = p; } } }, icone("pasta"), "Procurar")),
    h("button.btn.prim.grande", { on: { click: async () => {
      try {
        S.estado = await api("escolher_pasta", { pasta: campo.value.trim() });
        if (S.estado.plantada) toast(`Pronto: o Summa já veio com ${num(S.estado.estatisticas?.questoes)} questões e ${num(S.estado.estatisticas?.provas)} provas.`);
        iniciar();
      } catch (e) { erro(e); }
    } } }, "Usar esta pasta"))));
}

async function telaPerfis() {
  await recarregarEstado();
  const us = S.estado.usuarios || [];
  const cores = ["#D9A441", "#5BA7E8", "#3DBE84", "#B07BF0", "#F06B54", "#4FC2B5"];
  const nome = h("input", { type: "text", placeholder: "Seu nome", maxlength: 40 });
  const criar = async () => {
    if (!nome.value.trim()) return nome.focus();
    try {
      const { id } = await api("criar_usuario", { nome: nome.value.trim(), cor: cores[us.length % cores.length] });
      await recarregarEstado();
      entrar(S.estado.usuarios.find((u) => u.id === id));
    } catch (e) { erro(e); }
  };
  nome.addEventListener("keydown", (e) => e.key === "Enter" && criar());
  limpar(raiz, h("div.boas-vindas", h("div.caixa",
    h("img.logo-grande", { src: "img/summa-simbolo.svg", alt: "", style: { height: "84px" } }),
    h("h1", us.length ? "Quem vai treinar?" : "Crie o seu perfil de atleta"),
    !us.length && S.estado.estatisticas?.questoes ? h("p.mudo", `${num(S.estado.estatisticas.questoes)} questões de ${num(S.estado.estatisticas.concursos)} concursos já estão aqui. Só falta o seu nome.`) : null,
    us.length ? h("div.perfis", us.map((u) => h("div.perfil", { on: { click: () => entrar(u) } },
      h("div.avatar", { style: { background: u.cor || "#D9A441" } }, u.nome[0].toUpperCase()), h("div", { style: { fontWeight: 600 } }, u.nome)))) : null,
    h("div.linha", { style: { justifyContent: "center", marginTop: "18px" } }, nome, h("button.btn" + (us.length ? "" : ".prim"), { on: { click: criar } }, us.length ? "Novo usuário" : "Criar")),
    h("p.mudo", { style: { fontSize: "12.5px", marginTop: "18px" } }, "Cada usuário tem o seu rating, as suas respostas e a sua revisão. As questões são compartilhadas."))));
  setTimeout(() => !us.length && nome.focus(), 50);
}

async function entrar(u) {
  S.usuario = u;
  local.gravar("usuario", u.id);
  const concursos = S.estado.concursos || [];
  const escolhido = u.concurso_ativo || local.ler("concurso:" + u.id);
  // perfil novo com mais de um concurso no banco: ele escolhe (D-058); até lá as telas usam o
  // primeiro com questões, sem gravar a escolha
  const escolher = !escolhido && concursos.filter((c) => c.questoes > 0).length > 1;
  S.concurso = escolhido || concursos.find((c) => c.questoes > 0)?.id || concursos[0]?.id || null;
  if (S.concurso && !escolher && S.concurso !== u.concurso_ativo) api("definir_concurso", { usuario: u.id, concurso: S.concurso }).catch(() => {});
  montarCasca();
  relogio.iniciar(u.id);
  atualizarTopo();
  ir(escolher ? "concursos" : concursos.length ? "painel" : "ia");
}

export async function iniciar() {
  try {
    await recarregarEstado();
  } catch (e) {
    limpar(raiz, h("div.erro-caixa", "Não consegui falar com o núcleo do Summa: " + e));
    return;
  }
  if (!S.estado.pasta) return telaPasta();
  const us = S.estado.usuarios || [];
  const ultimo = local.ler("usuario");
  if (us.length === 1) return entrar(us[0]);
  if (us.length > 1 && ultimo && us.find((u) => u.id === ultimo) && local.ler("lembrar", true) === "sempre") return entrar(us.find((u) => u.id === ultimo));
  return telaPerfis();
}

// pasta de entrada: a IA solta arquivos, o Summa importa sozinho
setInterval(async () => {
  if (!S.estado?.pasta || S.tela === "sessao") return;
  try {
    const r = await api("processar_entrada");
    for (const x of r) {
      if (x.ok) toast(x.resultado.dificuldades && !x.resultado.questoes_novas && !x.resultado.questoes_atualizadas
        ? `Importado: ${x.arquivo} — dificuldade de ${x.resultado.dificuldades} questões classificada`
        : `Importado: ${x.arquivo} — ${x.resultado.questoes_novas} questões novas, ${x.resultado.questoes_atualizadas} atualizadas${x.resultado.correcoes ? ", correção registrada" : ""}`);
      else toast(`Recusado: ${x.arquivo} — ${x.resultado}`, "erro");
    }
    if (r.length) { await recarregarEstado(); S.painel = null; }
  } catch { /* silencioso */ }
}, 5000);

// atualização automática: 8 s depois de abrir, pergunta ao GitHub se há versão nova (só no app)
async function verificarAtualizacao() {
  if (!nativo.temApp) return;
  let a;
  try { a = await nativo.verificarAtualizacao(); } catch { return; } // sem internet: silencioso
  if (!a || document.querySelector(".atualizacao")) return;
  const botao = h("button.btn.prim", { on: { click: async () => {
    botao.disabled = true;
    botao.textContent = "Baixando…";
    try { await nativo.instalarAtualizacao(); } catch (x) { botao.disabled = false; botao.textContent = "Tentar de novo"; erro(x); }
  } } }, "Atualizar e reabrir");
  const caixa = h("div.atualizacao",
    h("div", h("b", `Summa ${a.versao} disponível`), h("span", ` (você usa a ${a.atual})`)),
    a.notas ? h("p", String(a.notas).slice(0, 280)) : null,
    h("div.linha", botao, h("button.btn.fantasma", { on: { click: () => caixa.remove() } }, "Depois")));
  document.body.append(caixa);
}
setTimeout(verificarAtualizacao, 8000);

// ---------------- paleta de comandos (Ctrl+K) e atalhos (?) ----------------
// Tudo o que o Summa faz, a duas teclas de distância: telas, modos de estudo, treinar qualquer
// assunto do edital, Foco. Digite parte do nome (sem acento também vale) e Enter.
const semAcento = (t) => String(t).normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
const estudar = async (opcoes) => (await import("./telas/jogar.js")).iniciarSessao(opcoes);

function comandos() {
  const lista = [];
  const add = (grupo, nome, f, ic = null, tecla = null) => lista.push({ grupo, nome, f, ic, tecla });
  const c = S.concurso;
  if (S.usuario && c) {
    add("Estudar", "Começar o Fluxo — o tutor escolhe cada questão", () => estudar({ modo: "fluxo", concurso: c, quantidade: Number(local.ler("fluxo-meta", 0)) || 30 }), "jogar", "F");
    add("Estudar", "Revisão do dia (FSRS)", () => estudar({ modo: "revisao", concurso: c }), "revisao");
    add("Estudar", "Questão ranqueada (conta no rating)", () => estudar({ modo: "avulsa", concurso: c }), "raio");
    add("Estudar", "Ranqueada por matéria (você escolhe a matéria, o Summa a questão)", () => ir("jogar", { aba: "materia" }), "alvo");
    add("Estudar", "Simulados deste concurso", () => ir("jogar", { aba: "simulados" }), "prova");
    add("Estudar", "Pontos fracos (lista com filtro de origem)", () => ir("jogar", { aba: "fracos" }), "alvo");
  }
  for (const [k, d] of Object.entries(TELAS)) if (!d.oculta && S.usuario) add("Ir para", d.nome, () => ir(k), d.icone);
  if (S.usuario && (S.estado?.concursos || []).length > 1) add("Ir para", "Qual concurso? Comparar os concursos com a sua medida", () => ir("concursos"), "grafico");
  if (S.usuario) {
    add("Foco", "Respiração guiada", () => ir("foco", { aba: "respiracao" }), "respirar");
    add("Foco", "Pomodoro — começar um bloco de estudo", () => ir("foco", { aba: "pomodoro" }), "foco");
    add("Foco", "Meditação", () => ir("foco", { aba: "meditacao" }), "alvo");
    add("Foco", "Bosque — as árvores do seu estudo", () => ir("foco", { aba: "bosque" }), "arvore");
    add("Estatísticas", "Relatório de hoje", () => ir("estatisticas", { periodo: "dia" }), "grafico");
    add("Estatísticas", "Relatório da semana", () => ir("estatisticas", { periodo: "semana" }), "grafico");
    add("Estatísticas", "Relatório do mês", () => ir("estatisticas", { periodo: "mes" }), "grafico");
    add("Estatísticas", "Relatório do ano", () => ir("estatisticas", { periodo: "ano" }), "grafico");
    add("Estatísticas", "O que funciona para você (descobertas)", () => ir("estatisticas", { periodo: "mes", rolar: "descobertas" }), "alvo");
    add("Estatísticas", "Retrospectiva — relembrar como foi", () => ir("estatisticas", { periodo: "ano", retrospectiva: true }), "livro");
  }
  // treinar qualquer assunto do edital (do painel já calculado), na ordem do tutor
  const ordem = new Map((S.painel?.tutor?.indices || []).map((x, i) => [x.a, i]));
  const assuntos = (S.painel?.disciplinas || []).flatMap((d) => (d.assuntos || []).map((a) => ({ ...a, disc: d.nome })));
  assuntos.sort((x, y) => (ordem.get(x.id) ?? 1e9) - (ordem.get(y.id) ?? 1e9));
  for (const a of assuntos) add("Treinar assunto", `${a.nome} · ${a.disc}`, () => estudar({ modo: "treino", concurso: c, quantidade: 15, filtro: { assunto: a.id, estado: null } }), "alvo");
  if (S.usuario) add("Conta", "Trocar de usuário", () => telaPerfis(), "usuario");
  add("Janela", "Tela cheia", () => nativo.telaCheia(), "cheia", "F11");
  add("Ajuda", "Atalhos de teclado", () => ajudaAtalhos(), null, "?");
  return lista;
}

function filtrar(lista, q) {
  const termos = semAcento(q).split(/\s+/).filter(Boolean);
  if (!termos.length) return lista.filter((x) => x.grupo !== "Treinar assunto").concat(lista.filter((x) => x.grupo === "Treinar assunto").slice(0, 5));
  const pont = [];
  for (const x of lista) {
    const alvo = semAcento(x.nome + " " + x.grupo);
    if (!termos.every((t) => alvo.includes(t))) continue;
    const nome = semAcento(x.nome);
    // começo do nome > começo de palavra > meio
    const p = termos.reduce((s, t) => s + (nome.startsWith(t) ? 3 : nome.includes(" " + t) ? 2 : 1), 0);
    pont.push([p, x]);
  }
  return pont.sort((a, b) => b[0] - a[0]).map((x) => x[1]);
}

function abrirPaleta() {
  if (document.querySelector(".paleta-fundo")) return;
  const todos = comandos();
  let vis = todos, ativo = 0;
  const campo = h("input.paleta-campo", { type: "text", placeholder: "O que você quer fazer? (ex.: fluxo, revisão, crase, respiração)", spellcheck: false });
  const lista = h("div.paleta-lista");
  const fundo = h("div.paleta-fundo", { on: { mousedown: (e) => e.target === fundo && fechar() } },
    h("div.paleta", h("div.paleta-topo", icone("filtro"), campo, h("span.tecla", "Esc")), lista,
      h("div.paleta-rodape", h("span", h("span.tecla", "↑"), h("span.tecla", "↓"), " escolher"), h("span", h("span.tecla", "Enter"), " fazer"), h("span", h("span.tecla", "?"), " atalhos"))));
  const fechar = () => fundo.remove();
  const rodar = (x) => { fechar(); try { x.f(); } catch (e) { erro(e); } };
  function desenhar() {
    lista.replaceChildren();
    let grupo = null;
    vis.slice(0, 60).forEach((x, i) => {
      if (x.grupo !== grupo) { grupo = x.grupo; lista.append(h("div.paleta-grupo", grupo)); }
      lista.append(h("div.paleta-item" + (i === ativo ? ".ativo" : ""), { on: { mousemove: () => { if (ativo !== i) { ativo = i; desenhar(); } }, click: () => rodar(x) } },
        h("span.ic", x.ic ? icone(x.ic) : null), h("span.nome", x.nome), x.tecla ? h("span.tecla", x.tecla) : null));
    });
    if (!vis.length) lista.append(h("div.paleta-vazio", "Nada com esse nome."));
    lista.querySelector(".ativo")?.scrollIntoView({ block: "nearest" });
  }
  campo.addEventListener("input", () => { vis = filtrar(todos, campo.value); ativo = 0; desenhar(); });
  campo.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") { e.preventDefault(); ativo = Math.min(ativo + 1, Math.min(vis.length, 60) - 1); desenhar(); }
    else if (e.key === "ArrowUp") { e.preventDefault(); ativo = Math.max(ativo - 1, 0); desenhar(); }
    else if (e.key === "Enter") { e.preventDefault(); if (vis[ativo]) rodar(vis[ativo]); }
    else if (e.key === "Escape") { e.preventDefault(); fechar(); }
    e.stopPropagation();
  });
  vis = filtrar(todos, "");
  document.body.append(fundo);
  desenhar();
  campo.focus();
}

function ajudaAtalhos() {
  const t = (...ks) => h("span.teclas", ks.map((k) => h("span.tecla", k)));
  const sec = (titulo, linhas) => h("div.atalhos-sec", h("div.rotulo", titulo), linhas.map(([k, d]) => h("div.linha.entre", h("span", d), k)));
  modal([h("h2", "Atalhos de teclado"),
    h("div.grade.g2", { style: { gap: "18px 28px", marginTop: "8px" } },
      sec("Em qualquer tela", [[t("Ctrl", "K"), "Paleta de comandos"], [t("?"), "Esta ajuda"], [t("F11"), "Tela cheia"]]),
      sec("Painel", [[t("F"), "Começar o Fluxo"]]),
      sec("Questão (treino, Fluxo, revisão)", [[t("A", "–", "E"), "Marcar alternativa"], [t("C", "E"), "Certo / Errado"], [t("1", "2", "3"), "Chute · Dúvida · Certeza"], [t("Enter"), "Confirmar"], [t("→"), "Próxima"], [h("span.mudo", "botão direito"), "Riscar alternativa"]]),
      sec("Simulado", [[t("←", "→"), "Questão anterior / próxima"], [t("K"), "Marquei no chute"]]),
      sec("Foco (estudo)", [[t("Espaço"), "Começar / pausar / voltar"], [t("D"), "Me distraí"], [t("+"), "5 minutos a mais"], [t("T"), "Terminar o bloco"]]),
      sec("Foco (respiração e meditação)", [[t("Espaço"), "Iniciar / pausar"], [t("R"), "Recomeçar"]]))]);
}

// atalhos globais
document.addEventListener("keydown", (e) => {
  if (e.key === "F11") { e.preventDefault(); nativo.telaCheia(); }
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); abrirPaleta(); return; }
  const digitando = ["INPUT", "TEXTAREA", "SELECT"].includes(document.activeElement?.tagName);
  if (e.key === "?" && !digitando && !document.querySelector(".modal-fundo, .paleta-fundo")) { e.preventDefault(); ajudaAtalhos(); }
});

iniciar();
