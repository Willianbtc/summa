//! PROMPTS PARA A IA DO ESTUDANTE e leitura das respostas estruturadas.
//!
//! O Summa não chama nenhuma IA: ele prepara o texto exato para a IA do estudante e lê de volta
//! um bloco JSON entre marcadores. Assim o programa funciona com qualquer IA, sem chave de API,
//! e o estudante decide o que envia. Dois jeitos de usar (D-040):
//! - **chat**: IA gratuita no navegador (ChatGPT, Gemini, Claude, Copilot…). O prompt leva tudo
//!   o que a IA precisa (questão, texto da aula, resumo do desempenho) e a aula acontece ali, na
//!   conversa, em partes curtas. Nada de arquivo, pasta ou linha de comando.
//! - **code**: Claude Code aberto na pasta do atleta. O prompt manda usar as habilidades, ler o
//!   relatório com `summa`, criar a aula HTML em `aulas/` e soltar questões em `entrada/`.

use crate::banco::Banco;
use anyhow::{anyhow, Result};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

pub const INICIO_BLOCO: &str = "<<<SUMMA";
pub const FIM_BLOCO: &str = "SUMMA>>>";

/// Que IA vai receber o prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModoIa {
    /// IA gratuita no navegador: o prompt é autossuficiente e a aula acontece na conversa.
    Chat,
    /// Claude Code na pasta do atleta: habilidades, `summa.exe`, `aulas/` e `entrada/`.
    Code,
}

impl ModoIa {
    /// "chat" (ou "gratis", "gratuita") → Chat; qualquer outra coisa → Code (o padrão antigo).
    pub fn de(txt: Option<&str>) -> ModoIa {
        match txt.map(|t| t.trim().to_lowercase()) {
            Some(t) if matches!(t.as_str(), "chat" | "gratis" | "gratuita" | "gratuito") => ModoIa::Chat,
            _ => ModoIa::Code,
        }
    }
}

/// Didática para quem está começando do zero (pedido do dono em 01/12/2026: o professor não
/// pode presumir nada; sigla sempre explicada; repetir é bom). Vale nos dois modos.
pub const DIDATICA: &str = "\nDIDÁTICA (a regra mais importante): trate-me como INICIANTE TOTAL neste assunto.\n\
- Explique como para uma pessoa qualquer na rua, que nunca ouviu falar do tema (o jeito de Feynman: coisas difíceis com palavras simples). \
Exemplo do dia a dia antes da regra; comparação com algo que todo mundo conhece.\n\
- Não presuma que eu sei nada. Antes de usar um conceito, apresente-o numa frase simples. Termo técnico, jurídico ou matemático só com a tradução na hora \
(ex.: \"tempestivo, isto é, dentro do prazo\"; \"montante, ou seja, o valor final com os juros\").\n\
- SIGLAS: toda sigla vem com o significado entre parênteses, e não só na primeira vez. Repita o significado sempre que a sigla voltar depois de alguns parágrafos. \
Ex.: RGPS (Regime Geral de Previdência Social), INSS (Instituto Nacional do Seguro Social), CF (Constituição Federal), LGPD (Lei Geral de Proteção de Dados).\n\
- Vá com calma: um passo de cada vez, sem pular etapa do raciocínio nem da conta. Mostre cada conta, até as que parecem óbvias.\n\
- Repetir é bom: quando um conceito ou uma sigla voltar, relembre em poucas palavras o que é (\"lembra da data focal? é o dia em que a gente junta todos os valores\"). \
Feche cada parte com um resumo de 2 ou 3 linhas.\n\
- Ao longo da explicação, faça perguntas curtas para eu conferir se entendi.\n\
- Tom de professor paciente e animado, que gosta de ensinar. Clareza vale mais que pressa.\n";

/// Fórmulas no chat: o `$$ … $$` é o que ChatGPT, Gemini e Claude desenham.
const FORMA_CHAT: &str = "\nFORMA (página que cansa não ensina):\n\
- Frases curtas, uma ideia por parágrafo, no máximo 3 linhas. Nunca um bloco de texto grudado.\n\
- Toda conta ou fórmula na sua própria linha, em LaTeX entre $$ e $$ (divisão como \\frac{a}{b}, potência como x^{2}). Nunca \"N / (1 + i)^n\" no meio da frase.\n\
- Conta em vários passos: um passo por linha, um embaixo do outro.\n\
- Títulos curtos que dizem a ideia; negrito só no que é regra, atalho ou armadilha.\n";

/// Forma das explicações: a beleza faz parte do ensino (o atleta pediu o "caderno caprichado").
const FORMA: &str = "\nFORMA (tão importante quanto o conteúdo; página que cansa não ensina):\n\
- Frases curtas, uma ideia por parágrafo, no máximo 3 linhas. Nunca um bloco de texto grudado.\n\
- Toda conta ou fórmula na sua própria linha, em destaque, nunca enfileirada no meio da frase.\n\
- Na aula HTML, fórmulas desenhadas de verdade: divisão como fração empilhada (\\frac), expoentes e raízes no lugar; \
nunca \"N / (1 + i)^n\" escrito por extenso nem fórmula em fonte de código. Contas em vários passos alinhadas no sinal de igual.\n\
- Seções curtas com título que diz a ideia; destaque só o que é regra, atalho ou armadilha.\n\n";

/// Aula antiga fora do padrão: migra para o modelo sem perder o conteúdo.
const MODELO_VISUAL: &str = "Se a aula estiver fora do padrão visual da habilidade summa-aula (fórmulas escritas na linha ou em fonte de código, \
texto amontoado), passe-a para o modelo `.claude/skills/summa-aula/modelo.html` mantendo o conteúdo, as simulações e os metadados.\n";

fn alternativas_txt(q: &Value) -> String {
    match q["alternativas"].as_object() {
        Some(m) => m.iter().map(|(k, v)| format!("({k}) {}", v.as_str().unwrap_or(""))).collect::<Vec<_>>().join("\n"),
        None if q["tipo"] == "ce" => "(C) Certo   (E) Errado".into(),
        None => String::new(),
    }
}

fn cabecalho(q: &Value) -> String {
    let mut partes = vec![];
    for k in ["concurso_nome", "banca", "ano", "cargo", "disciplina_nome", "assunto_nome"] {
        if let Some(x) = q[k].as_str() {
            partes.push(x.to_string());
        } else if let Some(n) = q[k].as_i64() {
            partes.push(n.to_string());
        }
    }
    partes.join(" · ")
}

fn sem_imagem(t: &str) -> String {
    t.lines()
        .map(|l| if l.starts_with("[[img:") { "[imagem — veja a figura na tela do Summa; se precisar, cole-a nesta conversa]" } else { l })
        .collect::<Vec<_>>()
        .join("\n")
}

impl Banco {
    /// O que o atleta marcou da última vez (só múltipla escolha e certo/errado).
    fn ultima_marcacao(&self, usuario: i64, questao: &str) -> Result<Option<String>> {
        Ok(self
            .c
            .query_row(
                "SELECT r.resposta FROM respostas r JOIN questoes q ON q.id = r.questao
                 WHERE r.usuario = ?1 AND r.questao = ?2 AND r.resposta IS NOT NULL AND q.tipo IN ('me', 'ce')
                 ORDER BY r.t DESC LIMIT 1",
                params![usuario, questao],
                |r| r.get::<_, String>(0),
            )
            .optional()?)
    }

    /// Engenharia reversa da questão: aula de como pensar na prova, com papel e caneta.
    /// Sem gabarito se o estudante ainda não respondeu. Modo `Code` (padrão da linha de comando).
    pub fn prompt_estudo(&self, questao: &str, usuario: Option<i64>) -> Result<String> {
        self.prompt_estudo_modo(questao, usuario, ModoIa::Code)
    }

    pub fn prompt_estudo_modo(&self, questao: &str, usuario: Option<i64>, modo: ModoIa) -> Result<String> {
        let respondeu = match usuario {
            Some(u) => self.c.query_row("SELECT COUNT(*) FROM questoes_vistas WHERE usuario = ?1 AND questao = ?2", params![u, questao], |r| r.get::<_, i64>(0))? > 0,
            None => false,
        };
        let q = self.questao_tela(questao, respondeu)?;
        let marcou = match (usuario, respondeu) {
            (Some(u), true) => self.ultima_marcacao(u, questao)?,
            _ => None,
        };
        let mut s = String::new();
        match modo {
            ModoIa::Chat => {
                s.push_str("Você vai ser meu professor particular nesta questão de concurso público. Quero a MAIOR NOTA da prova, ");
                s.push_str("mas preciso entender de verdade, do zero. Seja o melhor professor do mundo: claro como Feynman, rigoroso como a banca.\n");
                s.push_str(DIDATICA);
                s.push_str("\nCOMO CONDUZIR (aqui mesmo na conversa):\n");
                s.push_str("- Divida a aula nas partes abaixo e mande UMA parte por mensagem. No fim de cada parte, pergunte se pode seguir ou se ficou alguma dúvida, e espere a minha resposta.\n");
                s.push_str("1. Traduza a questão: o que ela pergunta, em palavras simples, e o significado de cada sigla e de cada termo técnico do enunciado.\n");
                s.push_str("2. A teoria mínima, do zero: os conceitos que a questão usa, com exemplo do dia a dia (e a lei ou a fórmula, se houver, explicada pedaço por pedaço).\n");
                if respondeu {
                    s.push_str("3. Engenharia reversa: o que a banca quis medir, qual item do edital, e a armadilha montada em cada alternativa errada.\n");
                } else {
                    s.push_str("3. Engenharia reversa: o que a banca quis medir e qual item do edital. Analise as alternativas SEM dizer qual é a certa e, antes da parte 4, peça a minha resposta.\n");
                }
                s.push_str("4. Resolução como na prova (papel e caneta, sem consulta): o que olhar primeiro, o que anotar, cada passo da conta ou do raciocínio e como eliminar alternativas.\n");
                s.push_str("5. Um atalho de prova, o erro mais comum e um resumo final para eu revisar (relembrando as siglas e as fórmulas).\n");
                s.push_str("6. Três questões inéditas no MESMO estilo e nível da banca (ou acima), UMA DE CADA VEZ, sem gabarito. Espere a minha resposta, corrija explicando o porquê e só então mande a próxima.\n");
                s.push_str("7. No fim, peça que eu explique a resolução com as minhas palavras e corrija a minha explicação.\n");
                s.push_str(FORMA_CHAT);
                if q["enunciado"].as_str().map_or(false, |e| e.contains("[[img:")) || q["texto"]["conteudo"].as_str().map_or(false, |e| e.contains("[[img:")) {
                    s.push_str("\nA questão tem imagem: eu colo a figura aqui na conversa. Se eu esquecer, peça.\n");
                }
            }
            ModoIa::Code => {
                s.push_str("Você é a comissão técnica de um atleta de concurso público que quer a MAIOR NOTA da prova. ");
                s.push_str("Seja o melhor professor do mundo para esta questão: claro como Feynman, rigoroso como a banca.\n");
                s.push_str(DIDATICA);
                s.push_str("\nFAÇA, NESTA ORDEM:\n");
                s.push_str("1. Traduza a questão para iniciante: o que ela pergunta, em palavras simples, cada sigla e cada termo técnico explicados.\n");
                s.push_str("2. Engenharia reversa: o que a banca quis medir, qual item do edital, e a armadilha montada em cada distrator.\n");
                s.push_str("3. A regra/teoria mínima que resolve esta questão e as parecidas, ensinada do zero (com a base legal ou a fórmula, se houver, explicada pedaço por pedaço).\n");
                s.push_str("4. Resolução como na prova (papel e caneta, sem consulta): o que olhar primeiro, o que anotar, o passo a passo e como eliminar alternativas.\n");
                s.push_str("5. Um atalho de prova, o erro mais comum e um resumo final que relembra as siglas e as fórmulas.\n");
                s.push_str("6. Três questões inéditas no MESMO estilo e nível (ou acima), sem gabarito; corrija quando eu responder.\n");
                s.push_str(FORMA);
                let aulas = self.aulas_da_questao(questao, usuario)?;
                if aulas.is_empty() {
                    s.push_str("Crie a aula em HTML interativo (animação, simulação ou esquema visual) em `aulas/` na pasta do Summa e me diga o caminho. ");
                    s.push_str("Use a habilidade summa-aula e parta do modelo `.claude/skills/summa-aula/modelo.html`: ele já traz a tipografia de leitura e desenha as fórmulas escritas como \\( … \\) e \\[ … \\].\n");
                    s.push_str(&format!(
                        "No <head> da aula, grave o bloco de metadados do Summa (formato em FORMATOS.md): <script type=\"application/json\" id=\"summa-aula\">{{\"versao\":1,\"questoes\":[\"{questao}\"],\"titulo\":\"...\",\"resumo\":\"...\",\"estado\":\"concluida|em-andamento\",\"criada\":\"AAAA-MM-DD\",\"continuacao\":\"o que falta\"}}</script>\n"
                    ));
                } else {
                    s.push_str("\nESTA QUESTÃO JÁ TEM AULA na pasta do Summa:\n");
                    for a in &aulas {
                        let estado = a["estado"].as_str().unwrap_or("estado não registrado");
                        let onde = a["continuacao"].as_str().map(|c| format!("; onde parou: {c}")).unwrap_or_default();
                        s.push_str(&format!("- {} — \"{}\" ({estado}{onde})\n", a["relativo"].as_str().unwrap_or(""), a["titulo"].as_str().unwrap_or("")));
                    }
                    s.push_str("Leia-a e continue/complete em vez de refazer do zero. Ao terminar, atualize o bloco de metadados <script id=\"summa-aula\"> dela (estado, continuacao, atualizada).\n");
                    s.push_str(MODELO_VISUAL);
                    if !respondeu {
                        s.push_str("A aula contém o gabarito: não a mostre nem a cite antes de eu responder.\n");
                    }
                }
                s.push_str("As questões inéditas, depois de resolvidas do zero e verificadas numa segunda passagem, vão também como pacote em `entrada/` (origem \"ia\", sem `prova`), com os ids em `pratica` no bloco da aula. Eu as resolvo pelo botão \"Resolver N questões desta aula\"; o treino da aula não conta no rating.\n");
            }
        }
        if !respondeu {
            s.push_str("\nATENÇÃO: eu ainda NÃO respondi esta questão. Não revele o gabarito nem diga qual alternativa é a certa até eu responder; me deixe tentar.\n");
        }
        s.push_str(&format!("\n--- QUESTÃO {} ---\n{}\n\n", q["id"].as_str().unwrap_or(""), cabecalho(&q)));
        if let Some(t) = q["texto"]["conteudo"].as_str() {
            s.push_str(&format!("TEXTO-BASE:\n{}\n\n", sem_imagem(t)));
        }
        s.push_str(&format!("{}\n\n{}\n", sem_imagem(q["enunciado"].as_str().unwrap_or("")), alternativas_txt(&q)));
        if respondeu {
            if let Some(c) = q["correta"].as_str() {
                s.push_str(&format!("\nGabarito: {c}\n"));
                if let Some(m) = &marcou {
                    if m.eq_ignore_ascii_case(c) {
                        s.push_str(&format!("Eu marquei {m} e acertei. Mesmo assim, quero dominar o assunto.\n"));
                    } else {
                        s.push_str(&format!("Eu marquei {m} e errei. Comece entendendo por que eu caí nessa alternativa.\n"));
                    }
                }
            }
            if let Some(c) = q["comentario"].as_str() {
                s.push_str(&format!("Comentário do banco: {c}\n"));
            }
        }
        Ok(s)
    }

    /// "Continuar com a IA": reabrir uma aula de `aulas/`, seguir de onde parou e atualizar os
    /// metadados. Avisa se a aula cobre questão que o atleta ainda não respondeu. Modo `Code`.
    pub fn prompt_continuar_aula(&self, arquivo: &str, usuario: Option<i64>) -> Result<String> {
        self.prompt_continuar_aula_modo(arquivo, usuario, ModoIa::Code)
    }

    pub fn prompt_continuar_aula_modo(&self, arquivo: &str, usuario: Option<i64>, modo: ModoIa) -> Result<String> {
        let a = self.aula(arquivo, usuario)?;
        let rel = a["relativo"].as_str().unwrap_or("");
        let titulo = a["titulo"].as_str().unwrap_or("");
        let pend: Vec<&str> = a["nao_respondidas"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect();
        let mut s = String::new();
        if modo == ModoIa::Chat {
            // a IA do navegador não lê a pasta: o texto da aula vai dentro do prompt
            let html = std::fs::read_to_string(self.pasta.join("aulas").join(arquivo)).unwrap_or_default();
            let texto = html_para_texto(&html);
            s.push_str(&format!("Você vai ser meu professor particular. Abaixo está o texto de uma aula de concurso público que eu já tenho, \"{titulo}\". "));
            s.push_str("Quero a MAIOR NOTA da prova e preciso dominar este assunto de verdade.\n");
            s.push_str(DIDATICA);
            s.push_str("\nCOMO CONDUZIR (aqui mesmo na conversa, UMA parte por mensagem, esperando a minha resposta):\n");
            s.push_str("1. Pergunte o que eu já lembro da aula e o que ficou confuso. O que eu não entendi, explique de novo de outro jeito, com outro exemplo.\n");
            s.push_str("2. Revise comigo os pontos principais, em partes curtas, relembrando as siglas e as fórmulas.\n");
            if a["estado"].as_str() != Some("concluida") {
                if let Some(c) = a["continuacao"].as_str() {
                    s.push_str(&format!("3. A aula parou aqui: \"{c}\". Continue a partir daí.\n"));
                }
            }
            s.push_str("4. Questões no estilo e no nível da banca, UMA DE CADA VEZ, sem gabarito. Espere a minha resposta, corrija explicando o porquê e só então mande a próxima.\n");
            s.push_str("5. No fim, peça que eu explique a ideia principal com as minhas palavras e corrija a minha explicação.\n");
            s.push_str(FORMA_CHAT);
            if !pend.is_empty() {
                s.push_str(&format!(
                    "\nATENÇÃO: a aula traz a resolução de questões que eu ainda NÃO respondi ({}). Não me conte essas respostas antes de eu tentar.\n",
                    pend.join(", ")
                ));
            }
            s.push_str(&format!("\n--- AULA: {titulo} ---\n{texto}\n--- FIM DA AULA ---\n"));
            return Ok(s);
        }
        s.push_str("Use a habilidade summa-aula. Você é a comissão técnica de um atleta de concurso público que quer a MAIOR NOTA da prova.\n\n");
        s.push_str(&format!("CONTINUE A AULA `{rel}` (na pasta do Summa) — \"{titulo}\".\n"));
        if let Some(r) = a["resumo"].as_str() {
            s.push_str(&format!("Resumo: {r}\n"));
        }
        let qs: Vec<&str> = a["questoes"].as_array().into_iter().flatten().filter_map(|q| q["id"].as_str()).collect();
        if !qs.is_empty() {
            s.push_str(&format!("Questões ligadas: {} (veja com `summa prompt-estudo <id>`).\n", qs.join(", ")));
        }
        match a["continuacao"].as_str() {
            Some(c) => s.push_str(&format!("Onde parou / o que falta: {c}\n")),
            None => s.push_str("Onde parou: não registrado. Descubra pelo conteúdo o que falta.\n"),
        }
        s.push_str(DIDATICA);
        s.push_str("\nFAÇA, NESTA ORDEM:\n");
        s.push_str("1. Leia o arquivo inteiro antes de mudar qualquer coisa.\n");
        s.push_str("2. Continue de onde parou e complete o que falta, sem refazer o que já está bom. Arquivo único (sem internet, sem bibliotecas externas). ");
        s.push_str("Se a aula presumir que eu já sei algo (sigla sem significado, termo sem tradução, conta que pula passo), corrija também.\n");
        s.push_str(MODELO_VISUAL);
        s.push_str(FORMA);
        s.push_str("3. Atualize o bloco <script type=\"application/json\" id=\"summa-aula\"> no <head> (formato em FORMATOS.md): \"estado\" (concluida ou em-andamento), \"continuacao\" (o que ainda falta), \"atualizada\" (data de hoje), e acrescente em \"questoes\" e \"taxons\" o que a aula passar a cobrir.");
        if !a["metadados"].as_bool().unwrap_or(false) {
            s.push_str(" Esta aula ainda NÃO tem o bloco: crie-o.");
        }
        s.push('\n');
        s.push_str("4. Questões inéditas novas: resolva do zero, verifique numa segunda passagem e grave também como pacote em `entrada/` (origem \"ia\"), para as respostas contarem no Summa.\n");
        s.push_str("5. Ensinar de volta: peça que eu explique a resolução com as minhas palavras e corrija.\n");
        if !pend.is_empty() {
            s.push_str(&format!("\nATENÇÃO: eu ainda NÃO respondi {} no Summa. A aula contém o gabarito: não o revele até eu tentar.\n", pend.join(", ")));
        }
        Ok(s)
    }

    /// Pedido ao treinador. No Claude Code, a IA lê o relatório sozinha com `summa desempenho`;
    /// na IA gratuita, o resumo do relatório vai dentro do prompt.
    pub fn prompt_treinador(&self, usuario: i64, concurso: &str, modo: ModoIa) -> Result<String> {
        let u = self.usuario(usuario)?;
        let mut s = String::new();
        if modo == ModoIa::Code {
            s.push_str(&format!(
                "Seja meu treinador no Summa (habilidade summa-treinador). Meu usuário é {usuario} ({}) e o concurso é {concurso}. \
                 Rode `./summa.exe desempenho --usuario {usuario} --concurso {concurso}`, leia o relatório e me dê o plano de hoje. \
                 Se faltar questão inédita nos meus pontos fracos, gere um pacote em entrada/.\n",
                u.nome
            ));
            s.push_str("Explique o plano em palavras simples: toda sigla com o significado entre parênteses e nenhum número sem dizer o que ele quer dizer.\n");
            return Ok(s);
        }
        let d = self.exportar_desempenho(usuario, concurso)?;
        let pct = |x: &Value| x.as_f64().map(|v| format!("{:.0}%", v * 100.0)).unwrap_or_else(|| "—".into());
        let c = &d["concurso"];
        s.push_str("Você vai ser o treinador de um candidato a concurso público que quer a MAIOR NOTA da prova. ");
        s.push_str("Abaixo está o meu relatório do Summa, o programa onde eu treino por questões.\n");
        s.push_str(DIDATICA);
        s.push_str("\nCOM O RELATÓRIO, FAÇA (uma parte por mensagem, esperando a minha resposta):\n");
        s.push_str("1. Em até 6 linhas: onde estou, o que vai bem, o que vai mal e o que ainda não foi medido. Com poucas respostas medidas, não chame de ponto fraco o que só não foi medido: o primeiro passo é medir (um simulado completo).\n");
        s.push_str("2. O plano de HOJE: o que estudar, quantas questões, em que ordem e quanto tempo. Comece pelos assuntos do topo de \"onde o estudo rende mais\".\n");
        s.push_str("3. O plano até a prova (ou das próximas 2 semanas, se não houver data), dia a dia ou semana a semana.\n");
        s.push_str("4. Para o assunto nº 1, uma mini-aula para iniciante e 3 questões no estilo da banca, uma de cada vez (espere a minha resposta e corrija).\n");
        s.push_str("Lembre que eu resolvo as questões no Summa: lá posso fazer simulados de provas anteriores, treinos por assunto, revisão e questões \"ranqueadas\".\n");
        s.push_str(FORMA_CHAT);
        s.push_str("\n--- MEU RELATÓRIO DO SUMMA ---\n");
        s.push_str(&format!(
            "Concurso: {} — banca {}, cargo {}.\n",
            c["nome"].as_str().unwrap_or(concurso),
            c["banca"].as_str().unwrap_or("?"),
            c["cargo"].as_str().unwrap_or("?")
        ));
        let hz = &d["horizonte"];
        match (hz["oficial"].as_bool(), hz["dias"].as_f64()) {
            (Some(true), Some(dias)) => s.push_str(&format!("Data da prova: {} (faltam {:.0} dias).\n", c["data_prova"].as_str().unwrap_or("?"), dias.max(0.0))),
            _ => s.push_str("Data da prova: ainda sem data oficial.\n"),
        }
        let n = &d["numeros"];
        let medidas = n["medidas"].as_i64().unwrap_or(0);
        s.push_str(&format!(
            "Questões respondidas: {} (medidas, isto é, respondidas pela 1ª vez: {medidas}); acerto geral {}; hoje {}.\n",
            n["respondidas"].as_i64().unwrap_or(0),
            pct(&n["acerto"]),
            n["hoje"].as_i64().unwrap_or(0)
        ));
        let r = &d["rating"];
        if let Some(rt) = r["r"].as_f64() {
            s.push_str(&format!(
                "Rating (nota de habilidade do Summa, como no xadrez): {rt:.0}, faixa {}{}.\n",
                r["faixa"]["rotulo"].as_str().unwrap_or("?"),
                if r["provisorio"].as_bool().unwrap_or(false) { ", ainda provisório (poucas respostas)" } else { "" }
            ));
        }
        let p = &d["previsao_hoje"];
        if medidas >= 30 {
            s.push_str(&format!(
                "Chance de aprovação hoje: {}; chance de ser eliminado: {}; nota provável {:.0} de {:.0} (corte estimado {:.0}).\n",
                pct(&p["p_aprov"]),
                pct(&p["p_elim"]),
                p["esperado"].as_f64().unwrap_or(0.0),
                p["max"].as_f64().unwrap_or(0.0),
                p["corte"].as_f64().unwrap_or(0.0)
            ));
        } else {
            s.push_str(&format!("Chance de aprovação: ainda não medida (só {medidas} respostas medidas; o Summa precisa de pelo menos 30).\n"));
        }
        if let Some(ds) = d["disciplinas"].as_array() {
            s.push_str("\nDomínio por disciplina (chance de acertar uma questão média do banco):\n");
            for x in ds {
                let fracos: Vec<String> = x["assuntos"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|a| a["sd"].as_f64().unwrap_or(9.0) < 0.9)
                    .filter(|a| a["dominio"].as_f64().unwrap_or(1.0) < 0.5)
                    .take(3)
                    .map(|a| format!("{} {}", a["nome"].as_str().unwrap_or(""), pct(&a["dominio"])))
                    .collect();
                s.push_str(&format!(
                    "- {}: {} ({} questões na prova){}\n",
                    x["nome"].as_str().unwrap_or(""),
                    pct(&x["dominio"]),
                    x["questoes_prova"].as_f64().map(|q| format!("{q:.0}")).unwrap_or_else(|| "?".into()),
                    if fracos.is_empty() { String::new() } else { format!("; mais fracos já medidos: {}", fracos.join(", ")) }
                ));
            }
        }
        if let Some(v) = d["valor_estudo"].as_array() {
            s.push_str("\nOnde o estudo rende mais (assuntos que mais aumentam a chance de aprovação, em ordem):\n");
            for (i, x) in v.iter().take(8).enumerate() {
                s.push_str(&format!("{}. {} (domínio {})\n", i + 1, x["nome"].as_str().unwrap_or(""), pct(&x["dominio"])));
            }
        }
        if let Some(e) = d["erros_recentes"].as_array().filter(|e| !e.is_empty()) {
            s.push_str("\nErros recentes, de todos os concursos (questão, assunto, o que marquei, a certa, por que errei):\n");
            let mut vistas = std::collections::HashSet::new();
            for x in e.iter().filter(|x| vistas.insert(x["questao"].as_str().unwrap_or("").to_string())).take(10) {
                s.push_str(&format!(
                    "- {} · {} · marquei {} · certa {} · {}\n",
                    x["questao"].as_str().unwrap_or(""),
                    x["assunto"].as_str().unwrap_or(""),
                    x["marcou"].as_str().unwrap_or("em branco"),
                    x["correta"].as_str().unwrap_or("?"),
                    x["causa"].as_str().unwrap_or("sem causa marcada")
                ));
            }
        }
        // ritmo (D-045): tempo por questão contra o orçamento da prova
        let rt = &d["ritmo"];
        if let (Some(orc), Some(ds)) = (rt["orcamento_s"].as_f64(), rt["disciplinas"].as_array().filter(|v| !v.is_empty())) {
            let mmss = |x: f64| format!("{}min{:02}s", (x / 60.0).floor() as i64, (x % 60.0).round() as i64);
            s.push_str(&format!(
                "\nMeu ritmo (tempo mediano por questão; a prova dá {} por questão, já guardando {:.0} min para a folha de respostas):\n",
                mmss(orc),
                rt["reserva_min"].as_f64().unwrap_or(0.0)
            ));
            for x in ds {
                let sit = match x["situacao"].as_str().unwrap_or("") {
                    "lento" => "LENTO: risco de faltar tempo",
                    "no-limite" => "no limite",
                    "folga" => "com folga",
                    _ => "poucas respostas",
                };
                s.push_str(&format!(
                    "- {}: {} ({} respostas, {sit})\n",
                    x["nome"].as_str().unwrap_or(""),
                    mmss(x["mediana_s"].as_f64().unwrap_or(0.0)),
                    x["n"].as_u64().unwrap_or(0)
                ));
            }
            if let (Some(pm), Some(dur)) = (rt["prova_no_seu_ritmo_min"].as_f64(), rt["duracao_min"].as_f64()) {
                s.push_str(&format!("No meu ritmo, a prova inteira levaria {pm:.0} min (ela tem {dur:.0}).\n"));
            }
        }
        let rev = &d["revisao"];
        s.push_str(&format!("\nRevisão espaçada: {} questões para rever hoje.\n", rev["hoje"].as_i64().unwrap_or(0)));
        if let Some(t) = d["plano"]["tarefas"].as_array().filter(|t| !t.is_empty()) {
            s.push_str("\nO que o próprio Summa sugere hoje:\n");
            for x in t.iter().take(5) {
                match x["detalhe"].as_str().filter(|d| !d.trim().is_empty()) {
                    Some(det) => s.push_str(&format!("- {}: {det}\n", x["titulo"].as_str().unwrap_or(""))),
                    None => s.push_str(&format!("- {}\n", x["titulo"].as_str().unwrap_or(""))),
                }
            }
        }
        s.push_str("--- FIM DO RELATÓRIO ---\n");
        Ok(s)
    }

    /// Prompt de correção de discursiva ou redação, com o bloco estruturado que o Summa lê.
    pub fn prompt_correcao(&self, resposta: i64) -> Result<String> {
        let (questao, texto): (String, Option<String>) = self
            .c
            .query_row("SELECT questao, resposta FROM respostas WHERE id = ?1", [resposta], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?
            .ok_or_else(|| anyhow!("resposta {resposta} não existe"))?;
        let q = self.questao_tela(&questao, true)?;
        let extra = &q["extra"];
        let max = extra["max"].as_f64().unwrap_or(if q["tipo"] == "red" { 100.0 } else { 10.0 });
        let mut s = String::new();
        s.push_str("Você é um corretor oficial da banca, rigoroso e justo. Corrija a resposta abaixo exatamente como a banca corrigiria.\n");
        s.push_str("Regras: o comando da questão manda; não seja bonzinho; aponte cada desvio com o trecho exato; dê a nota por critério.\n");
        s.push_str("Depois da correção comentada, reescreva o pior parágrafo do jeito que tiraria nota máxima.\n\n");
        s.push_str(&format!("--- QUESTÃO {} ({}) ---\n{}\n\n", questao, cabecalho(&q), sem_imagem(q["enunciado"].as_str().unwrap_or(""))));
        if let Some(t) = q["texto"]["conteudo"].as_str() {
            s.push_str(&format!("TEXTO DE APOIO:\n{}\n\n", sem_imagem(t)));
        }
        if let Some(r) = extra.get("rubrica") {
            s.push_str(&format!("CRITÉRIOS DA BANCA:\n{}\n\n", if let Some(x) = r.as_str() { x.to_string() } else { r.to_string() }));
        }
        if let Some(e) = extra.get("espelho") {
            s.push_str(&format!("ESPELHO / PADRÃO DE RESPOSTA:\n{}\n\n", if let Some(x) = e.as_str() { x.to_string() } else { e.to_string() }));
        }
        s.push_str(&format!("NOTA MÁXIMA: {max}\n\n--- RESPOSTA DO CANDIDATO ---\n{}\n--- FIM ---\n\n", texto.unwrap_or_default()));
        s.push_str("NO FIM, obrigatoriamente, devolva este bloco (JSON válido, entre os marcadores, sem nada dentro além do JSON):\n");
        s.push_str(&format!(
            "{INICIO_BLOCO}\n{}\n{FIM_BLOCO}\n",
            serde_json::to_string_pretty(&json!({
                "summa_correcao": 1,
                "resposta": resposta,
                "questao": questao,
                "nota": 0.0,
                "max": max,
                "criterios": [{"nome": "nome do critério", "nota": 0.0, "max": 0.0, "comentario": "por quê"}],
                "desvios": [{"tipo": "gramatica|coesao|conteudo|estrutura|comando", "trecho": "trecho exato", "correcao": "como deveria ser"}],
                "metas": ["meta 1 para a próxima", "meta 2", "meta 3"],
                "resumo": "uma frase"
            }))?
        ));
        s.push_str("\nSe você tiver acesso à pasta do Summa, salve também esse JSON em `entrada/correcao-<resposta>.json`: o Summa importa sozinho.\n");
        Ok(s)
    }
}

/// Texto legível de uma aula HTML, para colar numa IA que não lê arquivos: sem `<script>`,
/// `<style>` e `<svg>`, blocos viram linhas, entidades comuns decodificadas. As fórmulas ficam
/// como estão (`\( … \)`, `\[ … \]`), que toda IA entende.
pub fn html_para_texto(html: &str) -> String {
    let corpo = match (html.find("<main"), html.rfind("</main>")) {
        (Some(i), Some(f)) if f > i => &html[i..f],
        _ => match (html.find("<body"), html.rfind("</body>")) {
            (Some(i), Some(f)) if f > i => &html[i..f],
            _ => html,
        },
    };
    // tira os blocos que não são texto de leitura
    let mut t = corpo.to_string();
    // número da seção do modelo (`<span class="n">1</span>Título`) não pode grudar no título
    let marca = "<span class=\"n\">";
    while let Some(i) = t.find(marca) {
        let ini = i + marca.len();
        let Some(f) = t[ini..].find("</span>") else { break };
        let num = t[ini..ini + f].trim().to_string();
        t.replace_range(i..ini + f + "</span>".len(), &format!("{num}. "));
    }
    for tag in ["script", "style", "svg", "noscript", "template"] {
        loop {
            let baixo = t.to_lowercase();
            let Some(i) = baixo.find(&format!("<{tag}")) else { break };
            let fim_tag = format!("</{tag}>");
            let f = baixo[i..].find(&fim_tag).map(|f| i + f + fim_tag.len()).unwrap_or(t.len());
            t.replace_range(i..f, " ");
        }
    }
    let mut out = String::with_capacity(t.len());
    let mut resto = t.as_str();
    while let Some(i) = resto.find('<') {
        out.push_str(&resto[..i]);
        let Some(f) = resto[i..].find('>') else {
            resto = "";
            break;
        };
        let tag = resto[i + 1..i + f].trim_start_matches('/').split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("").to_lowercase();
        let fecha = resto[i + 1..].starts_with('/');
        match tag.as_str() {
            "p" | "div" | "section" | "article" | "br" | "tr" | "ol" | "ul" | "table" | "details" | "summary" | "dl" | "figure" | "blockquote" => out.push('\n'),
            "h1" | "h2" | "h3" | "h4" => out.push_str(if fecha { "\n" } else { "\n\n## " }),
            "li" if !fecha => out.push_str("\n- "),
            "dt" if !fecha => out.push_str("\n"),
            "dd" if !fecha => out.push_str(": "),
            "td" | "th" if !fecha => out.push_str(" | "),
            _ => {}
        }
        resto = &resto[i + f + 1..];
    }
    out.push_str(resto);
    let out = out
        .replace("&nbsp;", " ")
        .replace("&middot;", "·")
        .replace("&ndash;", "–")
        .replace("&mdash;", "—")
        .replace("&times;", "×")
        .replace("&rarr;", "→")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    // espaços e linhas em branco demais
    let mut linhas: Vec<String> = vec![];
    for l in out.lines() {
        let l = l.split_whitespace().collect::<Vec<_>>().join(" ");
        if l.is_empty() || l == "-" {
            if linhas.last().map_or(false, |x| !x.is_empty()) {
                linhas.push(String::new());
            }
        } else {
            linhas.push(l);
        }
    }
    let mut txt = linhas.join("\n").trim().to_string();
    if txt.chars().count() > 24_000 {
        txt = txt.chars().take(24_000).collect::<String>() + "\n[… aula cortada aqui por tamanho]";
    }
    txt
}

/// Acha o bloco estruturado num texto colado (entre marcadores, ou o primeiro JSON com a chave).
pub fn extrair_bloco(texto: &str) -> Result<Value> {
    if let (Some(i), Some(f)) = (texto.find(INICIO_BLOCO), texto.rfind(FIM_BLOCO)) {
        if f > i {
            let dentro = texto[i + INICIO_BLOCO.len()..f].trim();
            let dentro = dentro.trim_start_matches("```json").trim_start_matches("```").trim_end_matches("```").trim();
            return serde_json::from_str(dentro).map_err(|e| anyhow!("o bloco entre os marcadores não é JSON válido: {e}"));
        }
    }
    // fallback: primeiro objeto JSON que contenha "summa_correcao"
    let mut prof = 0i32;
    let mut ini = None;
    for (k, ch) in texto.char_indices() {
        match ch {
            '{' => {
                if prof == 0 {
                    ini = Some(k);
                }
                prof += 1;
            }
            '}' => {
                prof -= 1;
                if prof == 0 {
                    if let Some(i) = ini {
                        let cand = &texto[i..=k];
                        if cand.contains("summa_correcao") {
                            if let Ok(v) = serde_json::from_str::<Value>(cand) {
                                return Ok(v);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Err(anyhow!("não achei o bloco {INICIO_BLOCO} … {FIM_BLOCO} na resposta colada"))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn extrai_bloco_com_marcadores_e_sem() {
        let t = "blá blá\n<<<SUMMA\n{\"summa_correcao\":1,\"nota\":7.5}\nSUMMA>>>\nfim";
        assert_eq!(extrair_bloco(t).unwrap()["nota"], 7.5);
        let t2 = "texto {\"x\":1} e depois ```json\n{\"summa_correcao\":1,\"nota\":3}\n```";
        assert_eq!(extrair_bloco(t2).unwrap()["nota"], 3);
        assert!(extrair_bloco("nada").is_err());
    }

    #[test]
    fn texto_da_aula_sem_script_nem_estilo() {
        let html = "<html><head><style>p{color:red}</style><script>var x=1;</script></head><body><main>\
            <h2><span class=\"n\">1</span>A ideia</h2><p>O RGPS (Regime Geral) &amp; o \\(i = 5\\%\\).</p>\
            <script>desenhar()</script><svg><text>rótulo</text></svg><ul><li>um</li><li>dois</li></ul></main></body></html>";
        let t = html_para_texto(html);
        assert!(t.contains("## 1. A ideia"), "{t}");
        assert!(t.contains("O RGPS (Regime Geral) & o \\(i = 5\\%\\)."), "{t}");
        assert!(t.contains("- um") && t.contains("- dois"), "{t}");
        assert!(!t.contains("desenhar") && !t.contains("color") && !t.contains("rótulo"), "{t}");
    }

    #[test]
    fn modo_da_ia() {
        assert_eq!(ModoIa::de(Some("chat")), ModoIa::Chat);
        assert_eq!(ModoIa::de(Some("Gratuita")), ModoIa::Chat);
        assert_eq!(ModoIa::de(Some("code")), ModoIa::Code);
        assert_eq!(ModoIa::de(None), ModoIa::Code);
    }
}
