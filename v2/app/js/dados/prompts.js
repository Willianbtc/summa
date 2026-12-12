// A IA é do estudante: o Summa não chama IA nem pede chave. Ele monta o pedido certo para o
// momento (antes de responder, depois de errar, na dúvida, com certeza) e o atleta cola na IA
// que quiser (ChatGPT, Gemini, Claude). O que volta da IA (questões, nota de redação) entra por
// um bloco <<<SUMMA … SUMMA>>> colado de volta.

const DIDATICA = `COMO EXPLICAR
- Trate-me como iniciante neste assunto: palavras simples, um exemplo do dia a dia antes da regra.
- Todo termo técnico e toda sigla com o significado entre parênteses, de novo quando voltarem mais adiante.
- Um passo por vez, sem pular conta nem etapa do raciocínio. Toda conta na sua própria linha, em LaTeX entre $$ e $$.
- Mensagens curtas (até umas 15 linhas), uma ideia por parágrafo. Quando eu puder dar o próximo passo sozinho, peça que eu dê.
`;

const semImagem = (t) => String(t || "").replace(/\[\[img:[^\]]*\]\][^\n]*/g, "[figura — vou colar a imagem se precisar]").replace(/IMG\|\S+/g, "[figura]");

function questaoTxt(q, corpo, tb, revelar) {
  let s = `\n--- QUESTÃO ${q.id} ---\n`;
  const fonte = [corpo.banca, corpo.orgao, corpo.cargo, corpo.prova].filter(Boolean).join(" · ");
  if (fonte) s += `${fonte}\n`;
  if (tb?.conteudo) s += `\nTEXTO-BASE${tb.titulo ? ` (${tb.titulo})` : ""}:\n${semImagem(tb.conteudo)}\n`;
  s += `\n${semImagem(corpo.e)}\n`;
  if (q.tp === "ce") s += "\n(Julgue: CERTO ou ERRADO)\n";
  else {
    const alt = Array.isArray(corpo.alt) ? corpo.alt.map((t, i) => [String.fromCharCode(65 + i), t]) : Object.entries(corpo.alt || {});
    for (const [l, a] of alt) s += `${l}) ${semImagem(a)}\n`;
  }
  if (revelar) {
    s += `\nGabarito: ${q.tp === "ce" ? (q.g === "C" ? "CERTO" : "ERRADO") : q.g}\n`;
    const cm = String(corpo.cm || "").trim();
    if (cm.length > 25) s += `Comentário do banco: ${semImagem(cm)}\n`;
  }
  return s;
}

const NIVEL = (p) => (p == null ? "ainda não medido" : p < 0.45 ? `fraco (acerto ${Math.round(p * 100)}% numa questão média)` : p < 0.7 ? `médio (acerto ${Math.round(p * 100)}%)` : `bom (acerto ${Math.round(p * 100)}%)`);

/**
 * caso: "antes" (pedir ajuda sem gabarito) | "errou" (errou, branco ou chute) | "duvida" | "certeza"
 * r = {marcada, certeza, ms} · passoMin = minutos por questão na prova
 */
export function promptEstudo({ q, corpo, tb, caso, r, nivel, passoMin, assunto }) {
  let s = "Seja meu professor nesta questão de concurso. O objetivo é eu conseguir resolver sozinho na prova, com papel e caneta e no tempo da prova.\n\n";
  s += DIDATICA;
  s += `- Meu nível em ${assunto || "este assunto"}: ${NIVEL(nivel)}.\n`;
  if (r && caso !== "antes") {
    const marc = r.marcada == null ? "deixei em branco" : `marquei ${q.tp === "ce" ? (r.marcada === "C" ? "CERTO" : "ERRADO") : r.marcada}`;
    const cert = r.rapido ? "rápido demais para ter lido (na prática, um chute)" : r.certeza === "sei" ? "com certeza" : r.certeza === "acho" ? "na dúvida" : r.certeza === "chutei" ? "no chute" : "";
    const seg = Math.round((r.ms || 0) / 1000);
    const tempo = !r.ms ? "" : seg < 60 ? `, em ${seg} s` : `, em ${Math.floor(seg / 60)} min ${String(seg % 60).padStart(2, "0")} s`;
    const lento = passoMin && r.ms > passoMin * 60000 * 1.15 ? ` (a prova dá ${passoMin.toFixed(1).replace(".", ",")} min por questão: fui lento)` : "";
    s += `\nO QUE ACONTECEU\nEu ${marc} ${cert}${tempo}${lento}.\n`;
  }
  s += "\nO QUE FAZER\n";
  if (caso === "antes") {
    s += "Eu ainda NÃO respondi. Não diga a resposta, nem qual alternativa está certa ou errada, mesmo que eu peça. Ajude em escada, um degrau por mensagem, esperando eu tentar:\n";
    s += "1. O que a questão pergunta, com os termos traduzidos.\n2. Que conceito ou regra resolve (sem aplicar).\n3. O primeiro passo. Daí em diante, sou eu.\n";
  } else if (caso === "errou") {
    s += "1. Antes de explicar, pergunte como eu pensei e espere. Ache o ponto exato do erro.\n";
    s += "2. Ensine só o que falta para esta questão e resolva-a como na prova: o que olhar primeiro, cada passo, como eliminar alternativas e a armadilha da que eu marquei.\n";
    s += "3. Uma variação (outros números ou outra situação, mesmo raciocínio) para eu fazer sozinho. Resolva antes e confira por outro caminho; corrija só depois da minha resposta.\n";
    s += "4. Peça que eu explique a resolução em 2 ou 3 frases e corrija.\n5. Feche com 3 linhas: a regra, o atalho e a armadilha.\n";
  } else if (caso === "duvida") {
    s += "1. Pergunte em uma frase como eu cheguei na resposta e diga se o raciocínio estava certo ou se acertei por sorte.\n";
    s += "2. O caminho mais curto na prova e, em uma linha cada, a armadilha das alternativas erradas.\n";
    s += "3. Uma variação um pouco mais difícil para eu fazer sozinho (resolva e confira antes; corrija depois).\n4. Feche com 3 linhas: a regra, o atalho e a armadilha.\n";
  } else {
    s += "Uma resposta só, curta (até umas 10 linhas): o que a banca quis medir, o caminho mais rápido na prova e a armadilha de cada alternativa errada em uma linha. Termine perguntando se eu quero uma variação mais difícil.\n";
  }
  return s + questaoTxt(q, corpo, tb, caso !== "antes");
}

/** Pede à IA questões novas de um assunto, no formato que o Summa importa. */
export function promptGerarQuestoes({ exame, A, n = 10, banca, tipo, nivelPct }) {
  const D = exame.disc[A.d];
  const ce = tipo === "ce";
  return `Crie ${n} questões INÉDITAS de concurso público no estilo da banca ${banca || "do concurso"}, para treino.

Concurso: ${exame.nome}. Disciplina: ${D.nome}. Assunto: ${A.nome}.
Formato: ${ce ? "certo ou errado (julgue o item)" : `múltipla escolha com ${D.k} alternativas (A a ${String.fromCharCode(64 + D.k)})`}.
Meu acerto atual neste assunto: ${nivelPct != null ? nivelPct + "%" : "não medido"}. Faça a maioria no nível em que eu acerto cerca de 70%, e algumas mais difíceis.

Regras de qualidade:
- Cada questão cobra UM ponto do edital, sem ambiguidade; o gabarito precisa ser indiscutível (confira duas vezes).
- ${ce ? "Itens CERTO e ERRADO em proporção parecida; o erro do item ERRADO deve ser sutil, como a banca faz." : "Distratores plausíveis: cada alternativa errada representa um erro típico de quem estuda o assunto."}
- Comentário curto e didático: por que a correta está certa e a armadilha de cada errada.

Devolva SÓ o bloco abaixo, com o JSON válido entre as marcas (eu colo de volta no Summa):
<<<SUMMA
{"summa":1,"tipo":"pacote","concurso":"${exame.id}","questoes":[
  {"disciplina":"${D.id}","assunto":"${A.id}","tipo":"${ce ? "ce" : "me"}","banca":"${banca || ""}","nivel":3,
   "enunciado":"...",${ce ? "" : `"alternativas":["...","...","...","...","..."],`}"correta":"${ce ? "C ou E" : "A"}","comentario":"..."}
]}
SUMMA>>>
(nivel: 1 muito fácil … 5 muito difícil)`;
}

/** Redação: tema no estilo da banca, correção pelos critérios, nota de volta para o Summa. */
export function promptRedacao({ exame, banca }) {
  const r = exame.spec.redacao || {};
  return `Seja meu corretor de redação para o concurso ${exame.nome} (banca ${banca || "do edital"}).

1. Proponha UM tema no estilo da banca, com a coletânea curta de textos motivadores e as instruções da prova (gênero, número de linhas).
2. Espere eu escrever. Depois corrija pelos critérios da banca, critério por critério, com a nota de cada um e o trecho exato que tirou ponto.
3. Mostre a reescrita dos 3 piores trechos e as 3 mudanças que mais aumentariam a minha nota.
4. No fim, devolva a nota total neste bloco (eu colo de volta no Summa; nota máxima ${r.pontos || 100}):
<<<SUMMA
{"tipo":"redacao","nota":0,"max":${r.pontos || 100},"tema":"..."}
SUMMA>>>`;
}

/** Conversa de treinador: o retrato honesto do atleta para a IA ajudar a decidir. */
export function promptTreinador({ exame, resumo }) {
  return `Seja meu treinador para o concurso ${exame.nome}. Abaixo estão os meus números, medidos pelo Summa (modelo estatístico com incerteza; a previsão é Monte Carlo do edital). Use-os para:
1. Dizer, sem enfeite, onde estou e o que mais me afasta da vaga.
2. Montar comigo o plano das próximas 2 semanas (o Summa escolhe as questões; você me ajuda com teoria, constância e estratégia de prova).
3. Me cobrar: no fim de cada conversa, combine 1 compromisso medível.
Não invente números que não estão aqui.

${resumo}`;
}
