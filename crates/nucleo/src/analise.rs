//! ANÁLISE: modelos do usuário, rating, previsão, revisão FSRS, pontos fracos e plano do dia.

use crate::banco::{Banco, ItemInfo};
use crate::importar::agora;
use anyhow::Result;
use rusqlite::params;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use summa_motor::estrategia::{calibrar_ce, estimar_redacao, prior_redacao};
use summa_motor::estudo::{horizonte, projetar, valor_do_estudo_com, Horizonte, ID_REDACAO};
use summa_motor::fsrs::{self, OpcoesAgenda, Revisao};
use summa_motor::liga::{self, Rating};
use summa_motor::medida::Evento;
use summa_motor::meta::metacognicao;
use summa_motor::num::DIA_MS;
use summa_motor::previsao::{prever, OpcoesPrevisao};
use summa_motor::{Concurso, Modelo};

/// Peso de uma resposta repetida no modelo de conhecimento (pode ser memória do gabarito).
pub const W_REPETIDA: f64 = 0.35;

#[derive(Debug, Clone, Serialize)]
pub struct Resp {
    pub id: i64,
    pub sessao: Option<i64>,
    pub questao: String,
    pub resposta: Option<String>,
    pub y: Option<f64>,
    pub certeza: Option<u8>,
    pub causa: Option<String>,
    pub ms: Option<i64>,
    pub t: i64,
    pub ordem: Option<i64>,
    pub ranqueada: bool,
    pub primeira: bool,
    pub modo: Option<String>,
}

impl Banco {
    pub fn respostas_usuario(&self, usuario: i64) -> Result<Vec<Resp>> {
        let mut st = self.c.prepare(
            "SELECT id, sessao, questao, resposta, y, certeza, causa, ms, t, ordem, ranqueada, primeira, modo
             FROM respostas_validas WHERE usuario = ?1 ORDER BY t, id",
        )?;
        let v = st
            .query_map([usuario], |r| {
                Ok(Resp {
                    id: r.get(0)?,
                    sessao: r.get(1)?,
                    questao: r.get(2)?,
                    resposta: r.get(3)?,
                    y: r.get(4)?,
                    certeza: r.get::<_, Option<i64>>(5)?.map(|x| x as u8),
                    causa: r.get(6)?,
                    ms: r.get(7)?,
                    t: r.get(8)?,
                    ordem: r.get(9)?,
                    ranqueada: r.get::<_, i64>(10)? != 0,
                    primeira: r.get::<_, i64>(11)? != 0,
                    modo: r.get(12)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }
}

/// A resposta entra no modelo? (discursiva ainda sem correção não entra; anulada não entra)
fn evento_de(r: &Resp, it: &ItemInfo, w: f64) -> Option<Evento> {
    if it.anulada {
        return None;
    }
    let pendente = (it.tipo == "disc" || it.tipo == "red") && r.y.is_none();
    if pendente {
        return None;
    }
    let (disc, no) = it.chave();
    Some(Evento { t: r.t, disc, no, y: r.y, cz: r.certeza, c: it.c, b: it.b, vb: it.vb, w })
}

/// Modelo de CONHECIMENTO: todas as respostas (repetidas pesam menos).
pub fn modelo_conhecimento(resps: &[Resp], itens: &HashMap<String, ItemInfo>) -> Modelo {
    let evs: Vec<Evento> = resps
        .iter()
        .filter_map(|r| itens.get(&r.questao).and_then(|it| evento_de(r, it, if r.primeira { 1.0 } else { W_REPETIDA })))
        .collect();
    Modelo::replay(&evs)
}

/// Modelo RANQUEADO: só a primeira resposta a cada questão, em sessão ranqueada.
pub fn modelo_ranqueado(resps: &[Resp], itens: &HashMap<String, ItemInfo>, excluir_sessao: Option<i64>) -> Modelo {
    let evs: Vec<Evento> = resps
        .iter()
        .filter(|r| r.ranqueada && r.primeira && (excluir_sessao.is_none() || r.sessao != excluir_sessao))
        .filter_map(|r| itens.get(&r.questao).and_then(|it| evento_de(r, it, 1.0)))
        .collect();
    Modelo::replay(&evs)
}

impl Banco {
    /// Redações corrigidas do usuário: (instante, nota / máximo). Vêm das correções de questões
    /// de redação (ou marcadas `"tipo": "redacao"` no bloco da IA) e da nota de redação lançada
    /// ao entregar um simulado.
    pub fn redacoes_corrigidas(&self, usuario: i64) -> Result<Vec<(i64, f64)>> {
        let mut out = Vec::new();
        {
            let mut st = self.c.prepare(
                "SELECT c.t, c.nota, c.max FROM correcoes c LEFT JOIN questoes q ON q.id = c.questao
                 WHERE c.usuario = ?1 AND (q.tipo = 'red' OR json_extract(c.dados, '$.tipo') IN ('red', 'redacao'))",
            )?;
            let v = st.query_map([usuario], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?)))?;
            for x in v {
                let (t, n, m) = x?;
                if m > 0.0 {
                    out.push((t, (n / m).clamp(0.0, 1.0)));
                }
            }
        }
        let mut st = self.c.prepare(
            "SELECT COALESCE(fim, inicio), redacao_nota, concurso FROM sessoes WHERE usuario = ?1 AND redacao_nota IS NOT NULL AND descartada IS NULL",
        )?;
        let v = st.query_map([usuario], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, Option<String>>(2)?)))?;
        for x in v {
            let (t, n, c) = x?;
            let max = c.and_then(|c| self.concurso(&c).ok()).and_then(|cc| cc.spec.redacao.as_ref().map(|r| r.pontos)).unwrap_or(100.0);
            if max > 0.0 {
                out.push((t, (n / max).clamp(0.0, 1.0)));
            }
        }
        out.sort_by_key(|x| x.0);
        Ok(out)
    }

    /// O que a previsão precisa saber do atleta além do modelo (D-032): o nível de redação e,
    /// onde a errada desconta, a calibração da certeza no formato da prova (só 1ªs respostas).
    pub fn contexto_previsao(&self, usuario: i64, cc: &Concurso, resps: &[Resp], itens: &HashMap<String, ItemInfo>, t: i64) -> Result<OpcoesPrevisao> {
        let mut o = OpcoesPrevisao::em(t);
        if cc.spec.redacao.is_some() {
            o.redacao = Some(estimar_redacao(&self.redacoes_corrigidas(usuario)?, t, prior_redacao(cc)));
        }
        if cc.spec.pontuacao.errada < 0.0 {
            let tipo = cc.spec.formato.tipo.as_str();
            let dados: Vec<(f64, u8)> = resps
                .iter()
                .filter(|r| r.primeira)
                .filter_map(|r| {
                    let it = itens.get(&r.questao)?;
                    (it.tipo == tipo && !it.anulada).then_some(())?;
                    Some((r.y.filter(|y| *y == 0.0 || *y == 1.0)?, r.certeza?))
                })
                .collect();
            o.calib = Some(calibrar_ce(&dados, &cc.spec.pontuacao));
        }
        Ok(o)
    }

    /// Data da prova (oficial ou fictícia conservadora) para um usuário e concurso.
    pub fn horizonte(&self, usuario: i64, cc: &Concurso) -> Result<Horizonte> {
        let u = self.usuario(usuario)?;
        let inicio = u.config.get(format!("inicio_plano:{}", cc.id())).and_then(|x| x.as_i64()).unwrap_or(u.criado);
        let oficial = cc.spec.data_prova.as_deref().and_then(data_ms);
        Ok(horizonte(oficial, inicio, agora()))
    }

    /// Fez simulado completo deste concurso nos últimos 21 dias? (exigência de Mestre ou acima)
    /// Completo = com tamanho de prova do edital (D-042): treino de aula de 3 questões não vale.
    pub fn ativo_em_simulado(&self, usuario: i64, concurso: &str) -> Result<bool> {
        let desde = agora() - liga::DIAS_ATIVIDADE * DIA_MS as i64;
        let mut st = self.c.prepare(
            "SELECT nota FROM sessoes WHERE usuario = ?1 AND concurso = ?2 AND modo IN ('simulado','sob-medida') AND estado = 'finalizada' AND descartada IS NULL AND fim >= ?3",
        )?;
        let notas = st.query_map(params![usuario, concurso, desde], |r| r.get::<_, Option<String>>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(notas.into_iter().any(|n| self.nota_lida(Some(concurso), n).map_or(false, |v| v["parcial"] == false)))
    }

    pub fn rating(&self, usuario: i64, concurso: &str, excluir_sessao: Option<i64>) -> Result<Rating> {
        let cc = self.concurso(concurso)?;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        let m = modelo_ranqueado(&resps, &itens, excluir_sessao);
        Ok(liga::rating(&m, &cc, self.ativo_em_simulado(usuario, concurso)?, agora()))
    }

    pub fn registrar_rating(&self, usuario: i64, concurso: &str, sessao: Option<i64>) -> Result<Rating> {
        let r = self.rating(usuario, concurso, None)?;
        self.c.execute(
            "INSERT INTO historico_rating (usuario, concurso, t, rating, theta, sd, sessao) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![usuario, concurso, agora(), r.r, r.theta, r.sd, sessao],
        )?;
        Ok(r)
    }

    /// Agenda FSRS de todas as questões já respondidas.
    pub fn agenda_revisao(&self, usuario: i64, prova: Option<i64>) -> Result<Vec<fsrs::ItemAgenda>> {
        let itens = self.itens()?;
        let revs: Vec<Revisao> = self
            .respostas_usuario(usuario)?
            .into_iter()
            .filter_map(|r| {
                let it = itens.get(&r.questao)?;
                if it.anulada || ((it.tipo == "disc" || it.tipo == "red") && r.y.is_none()) {
                    return None;
                }
                Some(Revisao { t: r.t, q: r.questao.clone(), no: it.chave().1, y: r.y, cz: r.certeza })
            })
            .collect();
        Ok(fsrs::agenda(&revs, &OpcoesAgenda::em(agora(), prova)))
    }

    /// O painel do atleta: tudo o que a tela inicial mostra, calculado na hora.
    pub fn painel(&self, usuario: i64, concurso: &str) -> Result<Value> {
        let t = agora();
        let cc = self.concurso(concurso)?;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        let mk = modelo_conhecimento(&resps, &itens);
        let mr = modelo_ranqueado(&resps, &itens, None);
        let ativo = self.ativo_em_simulado(usuario, concurso)?;
        let rating = liga::rating(&mr, &cc, ativo, t);
        let hz = self.horizonte(usuario, &cc)?;

        // previsão hoje (modelo de conhecimento: é o que você sabe, não só o ranqueado), com as
        // regras do edital que dependem do atleta: redação e certo/errado (D-032)
        let mut o = self.contexto_previsao(usuario, &cc, &resps, &itens, t)?;
        o.n = 4000;
        let hoje = prever(&mk, &cc, &o);
        // projeção para o dia da prova
        let serie = self.serie_theta(usuario, concurso)?;
        let pj = projetar(&serie, hz.dias);
        let mut o2 = o.clone();
        o2.ajuste_global = pj.ganho;
        o2.sd_extra = pj.sd_extra;
        let no_dia = prever(&mk, &cc, &o2);

        // onde o estudo rende mais
        let mut ov = o.clone();
        ov.n = 800;
        let (_, valor) = valor_do_estudo_com(&mk, &cc, &ov, 0.5);

        // disciplinas: domínio, rating da disciplina, questões disponíveis
        let mut disciplinas = Vec::new();
        let vagas = cc.vagas();
        for (di, d) in cc.disc.iter().enumerate() {
            let vs: Vec<_> = vagas.iter().filter(|v| v.d == di).collect();
            let wt: f64 = vs.iter().map(|v| v.w).sum::<f64>().max(1e-9);
            let (mut th, mut var, mut dom) = (0.0, 0.0, 0.0);
            for v in &vs {
                let h = mr.habilidade(&cc, &v.a, t);
                th += v.w / wt * h.m;
                var += (v.w / wt).powi(2) * h.v;
                dom += v.w / wt * mk.dominio(&cc, &v.a, t).p;
            }
            let rd = liga::rating_de(th, var.sqrt(), dom, 0, ativo);
            let assuntos: Vec<Value> = cc
                .spec
                .disciplinas
                .get(di)
                .map(|sd| {
                    sd.assuntos
                        .iter()
                        .map(|a| {
                            let dm = mk.dominio(&cc, &a.id, t);
                            json!({"id": a.id, "nome": a.nome, "dominio": dm.p, "saber": dm.saber, "sd": dm.sd,
                                   "incidencia": a.incidencia, "edital": a.edital,
                                   "esperadas": vagas.iter().filter(|v| v.a == a.id).map(|v| v.esperadas).sum::<f64>()})
                        })
                        .collect()
                })
                .unwrap_or_default();
            disciplinas.push(json!({"id": d.id, "nome": d.nome, "questoes_prova": d.n, "peso": d.peso, "dominio": dom,
                "rating": rd.r, "faixa": rd.faixa, "assuntos": assuntos}));
        }

        // revisão FSRS
        let agenda = self.agenda_revisao(usuario, Some(hz.prova))?;
        let fim_dia = fim_do_dia(t);
        let fila = fsrs::fila(&agenda, fim_dia);
        let importantes = fila.iter().filter(|x| x.importante).count();

        // números do atleta
        let hoje_ini = fim_dia - DIA_MS as i64;
        let feitas_hoje = resps.iter().filter(|r| r.t >= hoje_ini).count();
        let dadas: Vec<&Resp> = resps.iter().filter(|r| r.y.is_some()).collect();
        let acerto = if dadas.is_empty() { None } else { Some(dadas.iter().map(|r| r.y.unwrap()).sum::<f64>() / dadas.len() as f64) };
        let mc = metacognicao(&resps.iter().filter_map(|r| Some((r.y?, r.certeza?))).collect::<Vec<_>>());
        let dias_ativos_30 = {
            let desde = t - 30 * DIA_MS as i64;
            let mut dias: Vec<i64> = resps.iter().filter(|r| r.t >= desde).map(|r| r.t / DIA_MS as i64).collect();
            dias.sort();
            dias.dedup();
            dias.len()
        };
        let disponiveis: i64 = self.c.query_row(
            "SELECT COUNT(*) FROM questoes q WHERE q.concurso = ?1 AND q.anulada = 0 AND q.suspensa = 0 AND q.tipo IN ('me','ce')
             AND NOT EXISTS (SELECT 1 FROM questoes_vistas r WHERE r.usuario = ?2 AND r.questao = q.id)",
            params![concurso, usuario],
            |r| r.get(0),
        )?;
        let historico = self.historico_rating(usuario, concurso)?;
        // Quanto o modelo já MEDIU: só a 1ª resposta a cada questão é medida limpa.
        let medidas = resps.iter().filter(|r| r.primeira).count();
        let mut plano = plano_do_dia(&hz, fila.len(), importantes, disponiveis, &valor, feitas_hoje, medidas);
        // redação que elimina e nunca foi medida: tarefa própria (antes do treino)
        if let (Some(rd), Some(est)) = (cc.spec.redacao.as_ref().filter(|r| r.pontos > 0.0), o.redacao) {
            if !est.medida && hz.fase != "vespera" {
                if let Some(ts) = plano["tarefas"].as_array_mut() {
                    let p_ok = hoje.redacao.as_ref().map_or(0.0, |r| r.p_ok);
                    let pos = ts.iter().position(|t| t["tipo"] == "fracos").unwrap_or(ts.len());
                    ts.insert(pos, json!({"tipo": "redacao", "titulo": "Escrever uma redação no tempo da prova e corrigir com a IA",
                        "detalhe": format!("A redação vale {} e elimina abaixo de {}.", rd.pontos, rd.minimo),
                        "porque": format!("Nenhuma redação corrigida: o Summa supõe {:.0}% de chance de você passar no mínimo, e isso pesa na sua chance de aprovação. Cada redação corrigida troca a suposição pela sua medida.", p_ok * 100.0)}));
                }
            }
        }

        Ok(json!({
            "concurso": {"id": cc.id(), "nome": cc.spec.nome, "curto": cc.spec.curto, "banca": cc.spec.banca, "cargo": cc.spec.cargo,
                         "data_prova": cc.spec.data_prova, "duracao_min": cc.spec.duracao_min, "classificacao": cc.spec.classificacao},
            "horizonte": hz,
            "rating": rating,
            "faixas": liga::significado_faixas(cc.disc.first().map_or(0.2, |d| d.c)),
            "previsao_hoje": hoje,
            "previsao_dia_da_prova": no_dia,
            "projecao": pj,
            "valor_estudo": valor.iter().take(10).collect::<Vec<_>>(),
            "disciplinas": disciplinas,
            "revisao": {"hoje": fila.len(), "importantes": importantes, "total": agenda.len()},
            "numeros": {"respondidas": resps.len(), "medidas": medidas, "hoje": feitas_hoje, "acerto": acerto, "dias_ativos_30": dias_ativos_30,
                        "disponiveis_ineditas": disponiveis, "auditoria": auditoria(&mk)},
            "metacognicao": mc,
            "armadilhas": self.armadilhas(&resps, &itens)?,
            "estrategia_ce": o.calib,
            "id_redacao": ID_REDACAO,
            "historico_rating": historico,
            "plano": plano,
        }))
    }

    /// θ da prova ao longo do tempo (fotos semanais, replay do modelo de conhecimento).
    pub fn serie_theta(&self, usuario: i64, concurso: &str) -> Result<Vec<(i64, f64)>> {
        let cc = self.concurso(concurso)?;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        if resps.len() < 30 {
            return Ok(vec![]);
        }
        let semana = 7 * DIA_MS as i64;
        let (ini, fim) = (resps.first().unwrap().t, agora());
        let mut out = Vec::new();
        let mut m = Modelo::novo();
        let mut i = 0;
        let mut corte = ini + semana;
        while corte <= fim + semana {
            while i < resps.len() && resps[i].t <= corte {
                let r = &resps[i];
                if let Some(it) = itens.get(&r.questao) {
                    if let Some(e) = evento_de(r, it, if r.primeira { 1.0 } else { W_REPETIDA }) {
                        m.observar(&e);
                    }
                }
                i += 1;
            }
            out.push((corte.min(fim), m.theta_prova(&cc, corte.min(fim)).theta));
            corte += semana;
        }
        Ok(out)
    }

    pub fn historico_rating(&self, usuario: i64, concurso: &str) -> Result<Vec<Value>> {
        let mut st = self.c.prepare("SELECT h.t, h.rating, h.sessao FROM historico_rating h WHERE h.usuario = ?1 AND h.concurso = ?2
             AND NOT EXISTS (SELECT 1 FROM sessoes s WHERE s.id = h.sessao AND s.descartada IS NOT NULL) ORDER BY h.t")?;
        let v = st
            .query_map(params![usuario, concurso], |r| Ok(json!({"t": r.get::<_, i64>(0)?, "r": r.get::<_, f64>(1)?, "sessao": r.get::<_, Option<i64>>(2)?})))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Relatório completo para a IA treinadora (vai para `saida/`).
    pub fn exportar_desempenho(&self, usuario: i64, concurso: &str) -> Result<Value> {
        let mut p = self.painel(usuario, concurso)?;
        let u = self.usuario(usuario)?;
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        // erros recentes com causa, certeza, a alternativa marcada e a armadilha em que caiu
        // (para a IA diagnosticar o equívoco e gerar questões contra ele)
        let erros: Vec<Value> = resps
            .iter()
            .rev()
            .filter(|r| r.y.map_or(false, |y| y < 0.5))
            .take(80)
            .filter_map(|r| {
                let it = itens.get(&r.questao)?;
                let armadilha = r.resposta.as_deref().and_then(|m| self.armadilha(&r.questao, m));
                Some(json!({"questao": r.questao, "assunto": it.assunto, "taxon": it.taxon, "marcou": r.resposta, "correta": it.correta,
                    "armadilha": armadilha, "certeza": r.certeza, "causa": r.causa, "t": r.t}))
            })
            .collect();
        let causas = {
            let mut m: HashMap<String, u32> = HashMap::new();
            for r in &resps {
                if let Some(c) = &r.causa {
                    *m.entry(c.clone()).or_default() += 1;
                }
            }
            m
        };
        let medidas = p["numeros"]["medidas"].as_u64().unwrap_or(0) as usize;
        let mut leitura = vec![
            "rating = limite inferior de 84% de confiança; dominio = chance de acertar questão média do banco; valor_estudo = ganho na chance de aprovação se o assunto subir meio logit.".to_string(),
            "Só a 1ª resposta a cada questão é medida limpa (numeros.medidas). Questões não alcançadas no simulado (depois da última tocada) contam na nota da partida, mas não entram no modelo.".to_string(),
        ];
        if medidas < MEDIDAS_DIAGNOSTICO {
            leitura.push(format!(
                "ATENÇÃO: só {medidas} respostas medidas. Chance de aprovação e valor_estudo ainda são quase só o edital (prior do candidato médio): não chame de ponto fraco o que não foi medido; recomende um simulado completo antes de tudo."
            ));
        }
        if p["armadilhas"].as_array().map_or(false, |a| !a.is_empty()) {
            leitura.push("armadilhas = equívocos em que o atleta caiu (rótulo do distrator marcado, campo `distratores` da questão). Gere questões cujos distratores repitam essas armadilhas com roupa nova.".to_string());
        }
        p["versao"] = crate::versao();
        p["usuario"] = json!({"id": u.id, "nome": u.nome});
        p["erros_recentes"] = json!(erros);
        p["causas_do_erro"] = json!(causas);
        p["gerado_em"] = json!(chrono::Local::now().to_rfc3339());
        p["como_ler"] = json!(leitura);
        let dir = self.pasta.join("saida");
        let _ = std::fs::create_dir_all(&dir);
        let nome = format!("desempenho-{}-{}.json", u.id, concurso);
        std::fs::write(dir.join(&nome), serde_json::to_string_pretty(&p)?)?;
        Ok(p)
    }
}

/// Rótulo do equívoco de uma alternativa errada: `distratores: {"B": "rótulo"}` ou
/// `{"B": {"rotulo": "...", "explica": "..."}}`.
pub fn rotulo_distrator(extra: &Value, letra: &str) -> Option<String> {
    let d = extra.get("distratores")?.get(letra)?;
    let s = d.as_str().map(String::from).or_else(|| d.get("rotulo").and_then(|x| x.as_str()).map(String::from))?;
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

impl Banco {
    fn extra_da_questao(&self, questao: &str) -> Option<Value> {
        let s: Option<String> = self.c.query_row("SELECT extra FROM questoes WHERE id = ?1", [questao], |r| r.get(0)).ok().flatten();
        s.and_then(|s| serde_json::from_str(&s).ok())
    }

    /// A armadilha em que a pessoa caiu ao marcar `marcou` (se a questão a descreve).
    pub fn armadilha(&self, questao: &str, marcou: &str) -> Option<String> {
        let e = self.extra_da_questao(questao)?;
        rotulo_distrator(&e, marcou).or_else(|| e.get("armadilha").and_then(|x| x.as_str()).map(String::from))
    }

    /// Armadilhas recorrentes: o mesmo equívoco (rótulo do distrator marcado), por nó, em todas
    /// as respostas válidas erradas. É o diagnóstico de concepção errada que o acerto/erro
    /// sozinho não mostra (análise de distratores; Gierl, Bulut, Guo & Zhang 2017).
    pub fn armadilhas(&self, resps: &[Resp], itens: &HashMap<String, ItemInfo>) -> Result<Vec<Value>> {
        struct Ac {
            no: Option<String>,
            vezes: u32,
            com_certeza: u32,
            ultima: i64,
            questoes: Vec<String>,
        }
        let mut cache: HashMap<String, Option<Value>> = HashMap::new();
        let mut por: HashMap<(String, String), Ac> = HashMap::new();
        for r in resps.iter().filter(|r| r.y.map_or(false, |y| y < 0.5)) {
            let Some(m) = r.resposta.as_deref() else { continue };
            let e = cache.entry(r.questao.clone()).or_insert_with(|| self.extra_da_questao(&r.questao));
            let Some(rot) = e.as_ref().and_then(|e| rotulo_distrator(e, m)) else { continue };
            let it = itens.get(&r.questao);
            let no = it.and_then(|i| i.taxon.clone().or_else(|| i.assunto.clone()));
            let a = por.entry((no.clone().unwrap_or_default(), rot)).or_insert(Ac { no, vezes: 0, com_certeza: 0, ultima: 0, questoes: vec![] });
            a.vezes += 1;
            a.com_certeza += (r.certeza == Some(2)) as u32;
            a.ultima = a.ultima.max(r.t);
            if a.questoes.len() < 5 && !a.questoes.contains(&r.questao) {
                a.questoes.push(r.questao.clone());
            }
        }
        let mut v: Vec<((String, String), Ac)> = por.into_iter().collect();
        v.sort_by(|a, b| (b.1.vezes, b.1.com_certeza, b.1.ultima).cmp(&(a.1.vezes, a.1.com_certeza, a.1.ultima)));
        Ok(v.into_iter()
            .take(20)
            .map(|((_, rot), a)| json!({"armadilha": rot, "no": a.no, "vezes": a.vezes, "com_certeza": a.com_certeza, "ultima": a.ultima, "questoes": a.questoes}))
            .collect())
    }
}

fn auditoria(m: &Modelo) -> Value {
    if m.preq.n < 20 {
        return json!(null);
    }
    let n = m.preq.n as f64;
    json!({"n": m.preq.n, "brier": m.preq.brier / n, "logloss": m.preq.logloss / n,
           "faixas": m.preq.faixas.iter().map(|f| if f[0] > 0.0 { json!([f[0], f[1] / f[0]]) } else { json!([0, null]) }).collect::<Vec<_>>()})
}

/// Abaixo disto o modelo ainda não conhece o atleta: o plano começa por uma prova completa.
/// (Uma prova de 60 questões basta; o rating sai da classificação com 30 ranqueadas.)
pub const MEDIDAS_DIAGNOSTICO: usize = 40;

/// Plano do dia: a comissão técnica decide, o atleta executa.
fn plano_do_dia(
    hz: &Horizonte,
    revisoes: usize,
    importantes: usize,
    ineditas: i64,
    valor: &[summa_motor::estudo::ValorAssunto],
    feitas_hoje: usize,
    medidas: usize,
) -> Value {
    let mut tarefas = Vec::new();
    if hz.fase == "vespera" {
        tarefas.push(json!({"tipo": "descanso", "titulo": "Véspera: descanso ativo",
            "porque": "Sono consolida a memória (Walker 2017; Diekelmann & Born 2010). Revisão leve de 20 min no máximo, material da prova separado, dormir cedo."}));
        return json!({"fase": hz.fase, "tarefas": tarefas});
    }
    // Sem medida, "pontos fracos" e "chance de aprovação" são quase só o edital: o passo de
    // maior valor de informação é uma prova completa, que mede todas as disciplinas de uma vez.
    let diagnostico = medidas < MEDIDAS_DIAGNOSTICO;
    if diagnostico {
        tarefas.push(json!({"tipo": "diagnostico", "titulo": "Simulado diagnóstico: uma prova anterior completa, no tempo da prova",
            "detalhe": format!("O Summa mediu {medidas} respostas inéditas; precisa de pelo menos {MEDIDAS_DIAGNOSTICO} para conhecer você."),
            "porque": "Sem medida, a chance de aprovação parte do candidato médio e os \"pontos fracos\" são só o peso do edital. Uma prova completa mede todas as disciplinas de uma vez, treina o ritmo e destrava o resto do plano. Se parar no meio, as questões que você não alcançou não contam contra você."}));
    }
    if revisoes > 0 {
        tarefas.push(json!({"tipo": "revisao", "titulo": format!("Revisar {} questões vencidas", revisoes.min(80)),
            "detalhe": if importantes > 0 { format!("{importantes} erradas com certeza (prioridade máxima)") } else { String::new() },
            "porque": "FSRS: rever no momento em que a chance de lembrar cai para 90% dá o maior ganho de memória por minuto."}));
    }
    let (n_fracos, n_avulsas, simulado) = match hz.fase {
        "base" => (30, 15, "1 simulado completo por semana"),
        "construcao" => (30, 15, "1 simulado completo por semana, no horário da prova"),
        "reta-final" => (20, 10, "2 simulados completos por semana, no horário e duração da prova"),
        _ => (10, 5, "1 ensaio geral 3 ou 4 dias antes da prova; depois, só revisão"),
    };
    if let Some(top) = valor.first() {
        let nomes: Vec<String> = valor.iter().take(3).map(|v| v.nome.clone()).collect();
        tarefas.push(json!({"tipo": "fracos",
            "titulo": if diagnostico { format!("Treino onde a nota mais rende: {n_fracos} questões") } else { format!("Treino de pontos fracos: {n_fracos} questões") },
            "detalhe": nomes.join(" · "),
            "porque": if diagnostico {
                "Por enquanto a ordem vem do peso de cada assunto na prova (edital e incidência da banca), não de fraquezas medidas. Depois do diagnóstico ela passa a mirar os seus pontos fracos de verdade.".to_string()
            } else if top.d_aprov >= 0.0005 {
                format!("São os assuntos onde estudar mais aumenta a chance de aprovação (o 1º vale +{:.1} ponto percentual por meio logit).", top.d_aprov * 100.0)
            } else {
                format!("São os assuntos que mais somam nota esperada (+{:.2} ponto no 1º) e mais reduzem o risco de eliminação.", top.d_pontos)
            }}));
    }
    if ineditas > 0 {
        tarefas.push(json!({"tipo": "avulsa", "titulo": format!("{n_avulsas} questões ranqueadas"),
            "porque": "Medida limpa do seu nível: questão inédita, escolhida na dificuldade que mais informa."}));
    }
    if !diagnostico {
        tarefas.push(json!({"tipo": "simulado", "titulo": "Simulado", "detalhe": simulado,
            "porque": "Prova completa treina ritmo, resistência e estratégia; é o que a previsão mais precisa para ser confiável."}));
    }
    json!({"fase": hz.fase, "dias": hz.dias, "oficial": hz.oficial, "feitas_hoje": feitas_hoje, "medidas": medidas, "diagnostico": diagnostico, "tarefas": tarefas})
}

pub fn data_ms(d: &str) -> Option<i64> {
    let nd = chrono::NaiveDate::parse_from_str(d.get(..10)?, "%Y-%m-%d").ok()?;
    // 8h da manhã, horário de Brasília (11h UTC): hora típica de início de prova
    Some(nd.and_hms_opt(11, 0, 0)?.and_utc().timestamp_millis())
}

pub fn fim_do_dia(t: i64) -> i64 {
    use chrono::{Local, TimeZone};
    let dt = Local.timestamp_millis_opt(t).single().unwrap_or_else(Local::now);
    let fim = dt.date_naive().and_hms_opt(23, 59, 59).unwrap();
    Local.from_local_datetime(&fim).single().map(|x| x.timestamp_millis()).unwrap_or(t)
}
