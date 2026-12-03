//! DIFICULDADE PELA IA COM PROTOCOLO (D-046).
//!
//! O gargalo da medida é a dificuldade das questões: quase todas valem "média" (AVALIACAO 4.1),
//! então acertar uma difícil vale o mesmo que acertar uma fácil e a seleção pela
//! dificuldade-alvo vira sorteio. Enquanto não há respostas de muita gente para calibrar, a IA
//! do estudante classifica cada questão numa régua fixa de 5 níveis, resolvendo a questão,
//! contando passos, conteúdos e armadilhas e comparando com as oficiais do mesmo nó. O Summa
//! grava (tabela `dificuldades`), usa no lugar do "média" e AUDITA: a classificação só é boa se
//! prever o acerto real melhor do que "tudo média" (`analise::auditoria_dificuldade`).
//!
//! Aqui: a cobertura (quanto do edital já está classificado) e o prompt do protocolo.

use crate::banco::Banco;
use crate::importar::PROTOCOLO_DIFICULDADE;
use anyhow::{bail, Result};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

/// A régua: o que cada nível quer dizer (chance de um candidato médio e preparado acertar uma
/// múltipla escolha de 5 alternativas, pela própria escala do Summa: nível 3 = b 0 = 60%).
pub const REGUA: [(u8, &str, &str, &str); 5] = [
    (1, "muito fácil", "~82%", "um passo; conceito direto e muito cobrado; nenhuma armadilha de verdade"),
    (2, "fácil", "~72%", "1 ou 2 passos; conceito comum; a armadilha existe mas se vê de longe"),
    (3, "média", "~60%", "2 ou 3 passos, ou um detalhe do conteúdo; uma armadilha plausível. É a questão típica da banca"),
    (4, "difícil", "~48%", "3 passos ou mais, combina dois conteúdos, cobra a exceção da regra ou tem leitura que engana"),
    (5, "muito difícil", "~38%", "raciocínio longo, conteúdo raro do edital ou duas armadilhas fortes; poucos acertam"),
];

/// Filtro do lote a classificar.
#[derive(Debug, Clone, Default)]
pub struct FiltroDificuldade {
    /// Disciplina DESTE edital (id da spec).
    pub disciplina: Option<String>,
    /// Começo do nó da taxonomia (ex.: `mat.proporcao`).
    pub taxon: Option<String>,
    pub limite: usize,
    /// Também as já classificadas (por outra IA ou para revisar).
    pub refazer: bool,
}

/// Questão candidata: id, nó, assunto do edital, se é do próprio concurso, se é oficial.
struct Cand {
    id: String,
    taxon: String,
    assunto: String,
    propria: bool,
    oficial: bool,
}

impl Banco {
    /// Classificações gravadas: questão → [(autor, nível, porque)].
    fn classificacoes(&self) -> Result<HashMap<String, Vec<(String, i64, Option<String>)>>> {
        let mut st = self.c.prepare("SELECT questao, autor, nivel, porque FROM dificuldades ORDER BY t")?;
        let mut m: HashMap<String, Vec<(String, i64, Option<String>)>> = HashMap::new();
        for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, Option<String>>(3)?)))? {
            let (q, a, n, p) = r?;
            m.entry(q).or_default().push((a, n, p));
        }
        Ok(m)
    }

    /// Questões que servem a este concurso (as dele e as da mesma banca nos nós do edital),
    /// objetivas e válidas, com o assunto do edital que treinam.
    fn candidatas(&self, concurso: &str) -> Result<Vec<Cand>> {
        let pool = self.pool(concurso)?;
        let itens = self.itens()?;
        let mut v = Vec::new();
        for (id, (assunto, propria)) in &pool.mapa {
            let Some(it) = itens.get(id) else { continue };
            if it.anulada || !(it.tipo == "me" || it.tipo == "ce") {
                continue;
            }
            let oficial: bool = self.c.query_row("SELECT origem = 'oficial' FROM questoes WHERE id = ?1", [id], |r| r.get(0)).unwrap_or(false);
            v.push(Cand {
                id: id.clone(),
                taxon: it.taxon.clone().unwrap_or_else(|| format!("{concurso}/{assunto}")),
                assunto: assunto.clone(),
                propria: *propria,
                oficial,
            });
        }
        Ok(v)
    }

    /// Quanto do edital já tem dificuldade classificada, por disciplina, e a distribuição dos
    /// níveis (régua inteira em uso, ou tudo puxado para o 3?).
    pub fn cobertura_dificuldade(&self, concurso: &str) -> Result<Value> {
        let cc = self.concurso(concurso)?;
        let itens = self.itens()?;
        let cands = self.candidatas(concurso)?;
        let mut por: BTreeMap<usize, (u32, u32, u32, u32)> = BTreeMap::new(); // disc -> (total, classificadas, próprias, próprias classificadas)
        let mut niveis = [0u32; 5];
        for c in &cands {
            let Some(d) = cc.ass.get(&c.assunto).map(|a| a.disc) else { continue };
            let e = por.entry(d).or_default();
            e.0 += 1;
            e.2 += c.propria as u32;
            if let Some(n) = itens.get(&c.id).and_then(|it| it.nivel_ia) {
                e.1 += 1;
                e.3 += c.propria as u32;
                niveis[(n.round().clamp(1.0, 5.0) as usize) - 1] += 1;
            }
        }
        let disciplinas: Vec<Value> = por
            .iter()
            .map(|(d, (t, k, p, pk))| {
                json!({"id": cc.disc[*d].id, "nome": cc.disc[*d].nome, "questoes": t, "classificadas": k,
                       "proprias": p, "proprias_classificadas": pk, "fracao": if *t > 0 { *k as f64 / *t as f64 } else { 0.0 }})
            })
            .collect();
        let (t, k) = por.values().fold((0, 0), |a, x| (a.0 + x.0, a.1 + x.1));
        let autores: Vec<Value> = {
            let mut st = self.c.prepare("SELECT autor, COUNT(*), MAX(t) FROM dificuldades GROUP BY autor ORDER BY 2 DESC")?;
            let v = st
                .query_map([], |r| Ok(json!({"autor": r.get::<_, String>(0)?, "questoes": r.get::<_, i64>(1)?, "ultima": r.get::<_, i64>(2)?})))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            v
        };
        Ok(json!({"concurso": concurso, "protocolo": PROTOCOLO_DIFICULDADE, "questoes": t, "classificadas": k,
                  "fracao": if t > 0 { k as f64 / t as f64 } else { 0.0 },
                  "niveis": {"1": niveis[0], "2": niveis[1], "3": niveis[2], "4": niveis[3], "5": niveis[4]},
                  "disciplinas": disciplinas, "autores": autores,
                  "proximo": "summa prompt-dificuldade --concurso <id> [--disciplina D] [--limite 25]"}))
    }

    /// Prompt do protocolo `ancoras-1` para a IA (Claude Code na pasta do atleta) classificar a
    /// dificuldade de um lote de questões e gravar o pacote em `entrada/`. Escolhe primeiro os
    /// nós que mais pesam na prova; mantém os nós inteiros (comparar questões do mesmo nó entre
    /// si é o que dá firmeza à classificação); mostra, de cada nó, as já classificadas como régua.
    pub fn prompt_dificuldade(&self, concurso: &str, f: &FiltroDificuldade) -> Result<String> {
        let cc = self.concurso(concurso)?;
        // a dificuldade atual não entra no prompt: a classificação é às cegas
        let feitas = self.classificacoes()?;
        let disc_idx = match &f.disciplina {
            Some(d) => Some(cc.disc.iter().position(|x| &x.id == d).ok_or_else(|| {
                anyhow::anyhow!("disciplina '{d}' não existe no edital (há: {})", cc.disc.iter().map(|x| x.id.as_str()).collect::<Vec<_>>().join(", "))
            })?),
            None => None,
        };
        // peso de cada assunto na prova (questões esperadas)
        let mut peso: HashMap<String, f64> = HashMap::new();
        for v in cc.vagas() {
            *peso.entry(v.a.clone()).or_default() += v.esperadas;
        }
        let todas = self.candidatas(concurso)?;
        let mut nos: BTreeMap<String, Vec<&Cand>> = BTreeMap::new();
        for c in &todas {
            if disc_idx.map_or(false, |d| cc.ass.get(&c.assunto).map(|a| a.disc) != Some(d)) {
                continue;
            }
            if f.taxon.as_deref().map_or(false, |t| !c.taxon.starts_with(t)) {
                continue;
            }
            nos.entry(c.taxon.clone()).or_default().push(c);
        }
        // nós por peso na prova (soma do peso dos assuntos que as questões treinam)
        let mut ordem: Vec<(String, f64)> = nos
            .iter()
            .map(|(t, cs)| {
                let p: f64 = cs.iter().map(|c| c.assunto.clone()).collect::<HashSet<_>>().iter().map(|a| peso.get(a).copied().unwrap_or(0.0)).sum();
                (t.clone(), p)
            })
            .collect();
        ordem.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
        let limite = if f.limite == 0 { 25 } else { f.limite };
        let mut lote: Vec<&Cand> = Vec::new();
        let mut regua: Vec<(String, Vec<&Cand>)> = Vec::new();
        for (t, _) in &ordem {
            if lote.len() >= limite {
                break;
            }
            let mut cs = nos[t].clone();
            // oficiais do próprio concurso primeiro: são o padrão da banca para este edital
            cs.sort_by(|a, b| (!a.propria, !a.oficial, &a.id).cmp(&(!b.propria, !b.oficial, &b.id)));
            let (ja, falta): (Vec<&Cand>, Vec<&Cand>) = cs.into_iter().partition(|c| feitas.contains_key(&c.id));
            let alvo: Vec<&Cand> = if f.refazer { ja.iter().chain(falta.iter()).copied().collect() } else { falta };
            if alvo.is_empty() {
                continue;
            }
            let cabe = limite - lote.len();
            lote.extend(alvo.into_iter().take(cabe.max(1)));
            if !f.refazer && !ja.is_empty() {
                regua.push((t.clone(), ja.into_iter().take(3).collect()));
            }
        }
        if lote.is_empty() {
            bail!("nada a classificar com esse filtro: todas as questões já têm dificuldade (use --refazer para revisar)");
        }

        let mut s = String::new();
        let _ = writeln!(s, "TAREFA: classificar a DIFICULDADE de {} questões do Summa pelo protocolo \"{PROTOCOLO_DIFICULDADE}\" (D-046).", lote.len());
        let _ = writeln!(s, "Concurso: {} ({}). Banca: {}.", if cc.spec.curto.is_empty() { &cc.spec.nome } else { &cc.spec.curto }, cc.id(), cc.spec.banca);
        s.push_str("ATENÇÃO: este texto traz os GABARITOS. Não mostre questões, alternativas nem gabaritos ao atleta (ele ainda vai resolver muitas delas e o rating dele precisa ficar justo). Na conversa, diga só quantas classificou e a distribuição dos níveis.\n\n");
        s.push_str("POR QUE ISTO IMPORTA: o Summa mede o atleta pela Teoria de Resposta ao Item (TRI). Sem dificuldade, toda questão vale \"média\": acertar uma difícil conta igual a acertar uma fácil, e a escolha da questão na dificuldade certa vira sorteio. A sua classificação entra no cálculo e é AUDITADA: o Summa compara a previsão do acerto real com e sem ela. Classificação preguiçosa (tudo 3) não ajuda; chute também não.\n\n");
        s.push_str("A RÉGUA (nível → chance de um candidato médio e preparado acertar, numa múltipla escolha de 5 alternativas):\n");
        for (n, nome, p, desc) in REGUA {
            let _ = writeln!(s, "  {n} = {nome} ({p}): {desc}.");
        }
        s.push_str("  Certo/errado: mesma régua, pelo esforço e pela armadilha (o acaso é 50%; uma \"média\" fica perto de 75% de acerto).\n\n");
        s.push_str("COMO CLASSIFICAR CADA QUESTÃO:\n");
        s.push_str("1. Resolva do zero SEM olhar o gabarito; só depois confira. Se você errou, isso é sinal de dificuldade: anote. Se achar que o gabarito está errado, comece o \"porque\" com \"GABARITO?\" e explique (o atleta pode reportar).\n");
        s.push_str("2. Conte: passos de raciocínio ou de cálculo; conteúdos combinados; tamanho da leitura; a armadilha mais forte (qual alternativa atrai e por quê).\n");
        s.push_str("3. Compare com a régua, com as outras questões do MESMO nó neste lote (as oficiais mostram o padrão da banca) e com a régua do nó (questões já classificadas), quando houver.\n");
        s.push_str("4. Dê um nível INTEIRO de 1 a 5. Use a régua inteira quando a questão pedir: a banca tem questões fáceis e difíceis de verdade.\n");
        s.push_str("5. Segunda passagem: ponha lado a lado as do mesmo nó. A ordem faz sentido (a mais fácil com o menor nível)? Ajuste o que destoar.\n");
        s.push_str("Imagem no enunciado ([[img:midia/...]]): abra o arquivo na pasta do atleta antes de classificar.\n\n");
        s.push_str("SAÍDA: grave UM arquivo em entrada/ com o nome dificuldades-<concurso>-<AAAAMMDD-HHMM>.json, exatamente neste formato:\n");
        let _ = writeln!(
            s,
            "{{\"summa\": 1, \"tipo\": \"dificuldades\", \"protocolo\": \"{PROTOCOLO_DIFICULDADE}\", \"autor\": \"<o seu modelo, ex.: claude-opus-5-5>\",\n \"itens\": [{{\"questao\": \"<id>\", \"nivel\": 3, \"porque\": \"2 passos (regra de três e porcentagem); armadilha: C soma as taxas\"}}]}}"
        );
        s.push_str("O Summa importa sozinho em até 5 segundos (ou rode ./summa.exe importar <arquivo>). Confira o resultado: questão inexistente ou nível fora de 1–5 aparecem como erro, item por item.\n");
        let _ = writeln!(s, "Depois: ./summa.exe dificuldades --concurso {} mostra a cobertura; rode de novo este comando para o próximo lote.\n", cc.id());

        // textos de apoio (uma vez cada)
        let mut telas: Vec<Value> = Vec::new();
        for c in &lote {
            telas.push(self.questao_tela(&c.id, true)?);
        }
        let mut textos: Vec<(String, Value)> = Vec::new();
        for q in &telas {
            if let (Some(tid), Some(t)) = (q["texto_id"].as_str(), q.get("texto").filter(|x| !x.is_null())) {
                if !textos.iter().any(|(id, _)| id == tid) {
                    textos.push((tid.to_string(), t.clone()));
                }
            }
        }
        if !textos.is_empty() {
            s.push_str("=== TEXTOS DE APOIO ===\n");
            for (tid, t) in &textos {
                let _ = writeln!(s, "--- texto {tid}{} ---\n{}\n", t["titulo"].as_str().map(|x| format!(": {x}")).unwrap_or_default(), t["conteudo"].as_str().unwrap_or(""));
            }
        }
        if !regua.is_empty() {
            s.push_str("=== RÉGUA DO NÓ (já classificadas; não reclassifique, só use para comparar) ===\n");
            for (t, cs) in &regua {
                for c in cs {
                    let q = self.questao_tela(&c.id, false)?;
                    let enun: String = q["enunciado"].as_str().unwrap_or("").chars().take(280).collect();
                    let cl = &feitas[&c.id];
                    let media = cl.iter().map(|x| x.1 as f64).sum::<f64>() / cl.len() as f64;
                    let porque = cl.last().and_then(|x| x.2.clone()).unwrap_or_default();
                    let _ = writeln!(s, "• [{t}] {} — nível {media:.1}{} — \"{}…\"", c.id, if porque.is_empty() { String::new() } else { format!(" ({porque})") }, enun.replace('\n', " "));
                }
            }
            s.push('\n');
        }
        s.push_str("=== QUESTÕES ===\n");
        let mut no_atual = String::new();
        for (i, (c, q)) in lote.iter().zip(&telas).enumerate() {
            if c.taxon != no_atual {
                no_atual = c.taxon.clone();
                let _ = writeln!(s, "\n## Nó {} · assunto do edital: {}", c.taxon, cc.nome_assunto(&c.assunto));
            }
            let origem = q["origem"].as_str().unwrap_or("?");
            let fonte = match origem {
                "oficial" => format!(
                    "OFICIAL {} {}{}",
                    q["banca"].as_str().unwrap_or(""),
                    q["ano"].as_i64().map(|a| a.to_string()).unwrap_or_default(),
                    q["prova"].as_str().map(|p| format!(" ({p})")).unwrap_or_default()
                ),
                o => format!("{o}{}", if c.propria { String::new() } else { format!(" (de {})", q["concurso"].as_str().unwrap_or("?")) }),
            };
            let tipo = if q["tipo"] == "ce" { "certo/errado" } else { "múltipla escolha" };
            let _ = writeln!(s, "\n### [{}] {} · {} · {}", i + 1, c.id, fonte, tipo);
            if let Some(tid) = q["texto_id"].as_str() {
                let _ = writeln!(s, "(usa o texto {tid})");
            }
            let _ = writeln!(s, "{}", q["enunciado"].as_str().unwrap_or(""));
            if let Some(alts) = q["alternativas"].as_object() {
                for (l, t) in alts {
                    let _ = writeln!(s, "{l}) {}", t.as_str().unwrap_or(""));
                }
            }
            let _ = writeln!(s, "GABARITO: {}", q["correta"].as_str().unwrap_or("?"));
            if f.refazer {
                if let Some(cl) = feitas.get(&c.id) {
                    let _ = writeln!(s, "(já classificada: {})", cl.iter().map(|x| format!("{} disse {}", x.0, x.1)).collect::<Vec<_>>().join("; "));
                }
            }
        }
        Ok(s)
    }
}

#[cfg(test)]
mod testes {
    use summa_motor::medida::b_do_nivel;

    #[test]
    fn regua_vale_o_que_diz() {
        // nível 3 = questão média (b 0); cada nível, 0,6 logit; a chance que a régua anuncia
        // para o candidato médio (θ = 0, 5 alternativas) é a do próprio modelo
        let p = |n: f64| 0.2 + 0.8 / (1.0 + b_do_nivel(n).exp());
        let anunciado = [0.82, 0.72, 0.60, 0.48, 0.38];
        for (i, a) in anunciado.iter().enumerate() {
            assert!((p(i as f64 + 1.0) - a).abs() < 0.01, "nível {}: {} × {}", i + 1, p(i as f64 + 1.0), a);
        }
        assert_eq!(b_do_nivel(9.0), b_do_nivel(5.0));
    }
}
