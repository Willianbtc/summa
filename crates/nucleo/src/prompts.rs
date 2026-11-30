//! PROMPTS PARA A IA DO ESTUDANTE e leitura das respostas estruturadas.
//!
//! O Summa não chama nenhuma IA: ele prepara o texto exato para a IA do estudante (Claude
//! Code, o melhor modelo disponível) e lê de volta um bloco JSON entre marcadores. Assim o
//! programa funciona com qualquer IA, sem chave de API, e o estudante decide o que envia.

use crate::banco::Banco;
use anyhow::{anyhow, Result};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

pub const INICIO_BLOCO: &str = "<<<SUMMA";
pub const FIM_BLOCO: &str = "SUMMA>>>";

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
    /// Engenharia reversa da questão: aula de como pensar na prova, com papel e caneta.
    /// Sem gabarito se o estudante ainda não respondeu.
    pub fn prompt_estudo(&self, questao: &str, usuario: Option<i64>) -> Result<String> {
        let respondeu = match usuario {
            Some(u) => self.c.query_row("SELECT COUNT(*) FROM respostas_vistas WHERE usuario = ?1 AND questao = ?2", params![u, questao], |r| r.get::<_, i64>(0))? > 0,
            None => false,
        };
        let q = self.questao_tela(questao, respondeu)?;
        let mut s = String::new();
        s.push_str("Você é a comissão técnica de um atleta de concurso público que quer a MAIOR NOTA da prova. ");
        s.push_str("Seja o melhor professor do mundo para esta questão: claro como Feynman, rigoroso como a banca.\n\n");
        s.push_str("FAÇA, NESTA ORDEM:\n");
        s.push_str("1. Engenharia reversa: o que a banca quis medir, qual item do edital, e a armadilha montada em cada distrator.\n");
        s.push_str("2. Resolução como na prova (papel e caneta, sem consulta): o que olhar primeiro, o que anotar, o passo a passo e como eliminar alternativas.\n");
        s.push_str("3. A regra/teoria mínima que resolve esta questão e as parecidas (com a base legal ou a fórmula, se houver).\n");
        s.push_str("4. Um atalho de prova e o erro mais comum.\n");
        s.push_str("5. Três questões inéditas no MESMO estilo e nível (ou acima), sem gabarito; corrija quando eu responder.\n");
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
        s.push_str("Se tiver acesso à pasta do Summa: as questões inéditas, depois de resolvidas do zero e verificadas numa segunda passagem, vão também como pacote em `entrada/` (origem \"ia\"), para minhas respostas contarem no Summa.\n");
        if !respondeu {
            s.push_str("\nATENÇÃO: eu ainda NÃO respondi. Não revele o gabarito até eu pedir; comece pelo passo 1 e me deixe tentar.\n");
        }
        s.push_str(&format!("\n--- QUESTÃO {} ---\n{}\n\n", q["id"].as_str().unwrap_or(""), cabecalho(&q)));
        if let Some(t) = q["texto"]["conteudo"].as_str() {
            s.push_str(&format!("TEXTO-BASE:\n{}\n\n", sem_imagem(t)));
        }
        s.push_str(&format!("{}\n\n{}\n", sem_imagem(q["enunciado"].as_str().unwrap_or("")), alternativas_txt(&q)));
        if respondeu {
            if let Some(c) = q["correta"].as_str() {
                s.push_str(&format!("\nGabarito: {c}\n"));
            }
            if let Some(c) = q["comentario"].as_str() {
                s.push_str(&format!("Comentário do banco: {c}\n"));
            }
        }
        Ok(s)
    }

    /// "Continuar com a IA": reabrir uma aula de `aulas/`, seguir de onde parou e atualizar os
    /// metadados. Avisa se a aula cobre questão que o atleta ainda não respondeu.
    pub fn prompt_continuar_aula(&self, arquivo: &str, usuario: Option<i64>) -> Result<String> {
        let a = self.aula(arquivo, usuario)?;
        let rel = a["relativo"].as_str().unwrap_or("");
        let mut s = String::new();
        s.push_str("Use a habilidade summa-aula. Você é a comissão técnica de um atleta de concurso público que quer a MAIOR NOTA da prova.\n\n");
        s.push_str(&format!("CONTINUE A AULA `{rel}` (na pasta do Summa) — \"{}\".\n", a["titulo"].as_str().unwrap_or("")));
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
        s.push_str("\nFAÇA, NESTA ORDEM:\n");
        s.push_str("1. Leia o arquivo inteiro antes de mudar qualquer coisa.\n");
        s.push_str("2. Continue de onde parou e complete o que falta, sem refazer o que já está bom. Arquivo único (sem internet, sem bibliotecas externas).\n");
        s.push_str(MODELO_VISUAL);
        s.push_str(FORMA);
        s.push_str("3. Atualize o bloco <script type=\"application/json\" id=\"summa-aula\"> no <head> (formato em FORMATOS.md): \"estado\" (concluida ou em-andamento), \"continuacao\" (o que ainda falta), \"atualizada\" (data de hoje), e acrescente em \"questoes\" e \"taxons\" o que a aula passar a cobrir.");
        if !a["metadados"].as_bool().unwrap_or(false) {
            s.push_str(" Esta aula ainda NÃO tem o bloco: crie-o.");
        }
        s.push('\n');
        s.push_str("4. Questões inéditas novas: resolva do zero, verifique numa segunda passagem e grave também como pacote em `entrada/` (origem \"ia\"), para as respostas contarem no Summa.\n");
        s.push_str("5. Ensinar de volta: peça que eu explique a resolução com as minhas palavras e corrija.\n");
        let pend: Vec<&str> = a["nao_respondidas"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect();
        if !pend.is_empty() {
            s.push_str(&format!("\nATENÇÃO: eu ainda NÃO respondi {} no Summa. A aula contém o gabarito: não o revele até eu tentar.\n", pend.join(", ")));
        }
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
}
