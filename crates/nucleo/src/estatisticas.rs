//! ESTATÍSTICAS E RELATÓRIOS (D-054): quanto, quando e como o atleta estuda, e o que funciona
//! para ele.
//!
//! - **Tempo de estudo** = união (sem contar o mesmo minuto duas vezes) dos blocos de foco
//!   menos as pausas declaradas e do tempo de cada questão respondida (`ms`, até 10 min por
//!   questão; questões a até 3 min uma da outra formam um trecho só: ler o comentário também é
//!   estudar). Respiração e meditação não são estudo: ficam na "calma".
//! - **Períodos**: dia (termina à meia-noite), semana (segunda a domingo), mês, ano, últimos N
//!   dias e tudo. Cada um comparado com o anterior; o período em andamento é comparado com o
//!   anterior ATÉ O MESMO PONTO (quarta à tarde contra a quarta à tarde da semana passada).
//! - **Rotina**: hora do dia, dia da semana, começo e fim típicos, episódios (estudo separado
//!   por mais de 30 min é outro episódio), constância (dias estudados ÷ dias do período).
//!   Sem "sequência de dias" (ofensiva): é mecânica de vício e o Summa não usa (VISAO.md).
//! - **Fragmentação**: pausas por hora de foco, motivos, trechos contínuos, a fração do foco
//!   em trechos de 25 min ou mais, distrações marcadas.
//! - **Resultado real**: rating (o que o atleta maximiza de verdade), acerto e acerto ACIMA do
//!   esperado pelo modelo (já descontada a dificuldade das questões).
//! - **Descobertas**: resíduo do modelo por hora do dia, cansaço, foco, respiração… com
//!   encolhimento e intervalo de 90% (`summa_motor::rotina`).

use crate::analise::{previsoes, Resp};
use crate::banco::Banco;
use crate::foco::Bloco;
use crate::importar::agora;
use anyhow::{bail, Result};
use chrono::{Datelike, Duration, Local, NaiveDate, TimeZone, Timelike};
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use summa_motor::rotina::{self, Iv};

const MIN: i64 = 60_000;
const HORA: i64 = 60 * MIN;
/// Teto do tempo de uma questão (resposta de 40 min é a questão aberta enquanto se fazia outra coisa).
const TETO_QUESTAO: i64 = 10 * MIN;
/// Questão sem tempo gravado vale 1 min.
const QUESTAO_SEM_MS: i64 = MIN;
/// Questões a até 3 min uma da outra formam um trecho só.
const PONTE_QUESTOES: i64 = 3 * MIN;
/// Estudo separado por mais de 30 min é outro episódio.
const SEPARA_EPISODIO: i64 = 30 * MIN;
/// Dia com menos que isto de estudo não conta como "dia estudado".
const DIA_ESTUDADO: i64 = 10 * MIN;
/// Trecho contínuo "longo" (a unidade clássica do Pomodoro).
const TRECHO_LONGO: i64 = 25 * MIN;

pub const DIAS_SEMANA: [&str; 7] = ["segunda", "terça", "quarta", "quinta", "sexta", "sábado", "domingo"];
const DIAS_CURTOS: [&str; 7] = ["seg", "ter", "qua", "qui", "sex", "sáb", "dom"];
const MESES: [&str; 12] = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
const MESES_CURTOS: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
/// Partes do dia: madrugada 0–6, manhã 6–12, tarde 12–18, noite 18–24.
pub const PARTES: [(&str, &str, u32, u32); 4] = [("madrugada", "de madrugada", 0, 6), ("manha", "de manhã", 6, 12), ("tarde", "à tarde", 12, 18), ("noite", "à noite", 18, 24)];

// ---------------------------------------------------------------------------- datas locais

pub fn local(t: i64) -> chrono::DateTime<Local> {
    Local.timestamp_millis_opt(t).single().unwrap_or_else(Local::now)
}
pub fn dia_de(t: i64) -> NaiveDate {
    local(t).date_naive()
}
/// Meia-noite (início) do dia no fuso local.
pub fn meia_noite(d: NaiveDate) -> i64 {
    let ndt = d.and_hms_opt(0, 0, 0).unwrap();
    Local.from_local_datetime(&ndt).earliest().map(|x| x.timestamp_millis()).unwrap_or_else(|| ndt.and_utc().timestamp_millis())
}
fn prox_dia(d: NaiveDate) -> NaiveDate {
    d.succ_opt().unwrap_or(d)
}
fn primeiro_do_mes(d: NaiveDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap()
}
fn ultimo_do_mes(d: NaiveDate) -> NaiveDate {
    let (y, m) = if d.month() == 12 { (d.year() + 1, 1) } else { (d.year(), d.month() + 1) };
    NaiveDate::from_ymd_opt(y, m, 1).unwrap().pred_opt().unwrap()
}
fn hhmm(min_do_dia: f64) -> String {
    let m = min_do_dia.round().rem_euclid(1440.0) as i64;
    format!("{:02}:{:02}", m / 60, m % 60)
}
/// "2 h 05", "45 min", "0 min".
pub fn fmt_min(min: f64) -> String {
    let m = min.round().max(0.0) as i64;
    if m < 60 { format!("{m} min") } else { format!("{} h {:02}", m / 60, m % 60) }
}
/// Uma casa decimal com vírgula.
pub fn dec1(x: f64) -> String {
    format!("{x:.1}").replace('.', ",")
}
fn data_txt(d: NaiveDate) -> String {
    format!("{} de {}", d.day(), MESES[d.month0() as usize])
}

// ---------------------------------------------------------------------------- janelas

/// Um período: [ini, fim) em ms; d0..=d1 em dias locais.
#[derive(Debug, Clone)]
pub struct Janela {
    pub tipo: String,
    pub d0: NaiveDate,
    pub d1: NaiveDate,
    pub ini: i64,
    pub fim: i64,
}

impl Janela {
    fn nova(tipo: &str, d0: NaiveDate, d1: NaiveDate) -> Janela {
        Janela { tipo: tipo.into(), d0, d1, ini: meia_noite(d0), fim: meia_noite(prox_dia(d1)) }
    }
    pub fn dias(&self) -> i64 {
        (self.d1 - self.d0).num_days() + 1
    }
    fn rotulo(&self) -> String {
        let (a, b) = (self.d0, self.d1);
        match self.tipo.as_str() {
            "dia" => format!("{}, {}", DIAS_SEMANA[a.weekday().num_days_from_monday() as usize], data_txt(a)),
            "mes" => format!("{} de {}", MESES[a.month0() as usize], a.year()),
            "ano" => format!("{}", a.year()),
            _ if a.year() == b.year() && a.month() == b.month() => format!("{} a {} de {} de {}", a.day(), b.day(), MESES[a.month0() as usize], a.year()),
            _ if a.year() == b.year() => format!("{} de {} a {} de {} de {}", a.day(), MESES_CURTOS[a.month0() as usize], b.day(), MESES_CURTOS[b.month0() as usize], a.year()),
            _ => format!("{}/{:02}/{} a {}/{:02}/{}", a.day(), a.month(), a.year(), b.day(), b.month(), b.year()),
        }
    }
    fn json(&self) -> Value {
        json!({"tipo": self.tipo, "de": self.d0.to_string(), "ate": self.d1.to_string(), "ini": self.ini, "fim": self.fim,
               "dias": self.dias(), "rotulo": self.rotulo()})
    }
}

/// A janela do período `tipo` que contém o dia `r` (`n` = dias, no tipo "dias").
pub fn janela(tipo: &str, n: i64, r: NaiveDate, primeiro: NaiveDate) -> Result<Janela> {
    Ok(match tipo {
        "dia" => Janela::nova("dia", r, r),
        "semana" => {
            let d0 = r - Duration::days(r.weekday().num_days_from_monday() as i64);
            Janela::nova("semana", d0, d0 + Duration::days(6))
        }
        "mes" => Janela::nova("mes", primeiro_do_mes(r), ultimo_do_mes(r)),
        "ano" => Janela::nova("ano", NaiveDate::from_ymd_opt(r.year(), 1, 1).unwrap(), NaiveDate::from_ymd_opt(r.year(), 12, 31).unwrap()),
        "dias" => {
            let n = n.clamp(1, 3660);
            Janela::nova("dias", r - Duration::days(n - 1), r)
        }
        "tudo" => Janela::nova("tudo", primeiro.min(r), r),
        outro => bail!("período desconhecido: {outro} (use dia, semana, mes, ano, dias ou tudo)"),
    })
}

/// O período anterior do mesmo tamanho (None em "tudo").
pub fn anterior(j: &Janela) -> Option<Janela> {
    let um = Duration::days(1);
    Some(match j.tipo.as_str() {
        "dia" => Janela::nova("dia", j.d0 - um, j.d0 - um),
        "semana" => Janela::nova("semana", j.d0 - Duration::days(7), j.d1 - Duration::days(7)),
        "mes" => {
            let fim = j.d0 - um;
            Janela::nova("mes", primeiro_do_mes(fim), fim)
        }
        "ano" => Janela::nova("ano", NaiveDate::from_ymd_opt(j.d0.year() - 1, 1, 1)?, NaiveDate::from_ymd_opt(j.d0.year() - 1, 12, 31)?),
        "dias" => Janela::nova("dias", j.d0 - Duration::days(j.dias()), j.d0 - um),
        _ => return None,
    })
}

// ---------------------------------------------------------------------------- dados

/// Tudo o que as estatísticas leem de um usuário, já em intervalos.
pub struct Dados {
    pub blocos: Vec<Bloco>,
    pub resps: Vec<Resp>,
    /// Tempo de estudo (união final, sem as pausas).
    pub estudo: Vec<Iv>,
    /// Trechos de foco dos blocos de estudo (sem as pausas).
    pub foco: Vec<Iv>,
    /// Trechos das questões (com a ponte de 3 min).
    pub questoes: Vec<Iv>,
    pub agora: i64,
}

fn intervalo_da_questao(r: &Resp) -> Option<Iv> {
    let respondeu = r.resposta.is_some() || r.y.is_some();
    let ms = match r.ms {
        Some(m) if m > 0 => m.min(TETO_QUESTAO),
        _ if respondeu => QUESTAO_SEM_MS,
        _ => return None,
    };
    Some((r.t - ms, r.t))
}

impl Banco {
    pub fn dados_rotina(&self, usuario: i64) -> Result<Dados> {
        let t = agora();
        let blocos = self.foco_blocos(usuario, 0, i64::MAX)?;
        let resps = self.respostas_usuario(usuario)?;
        let q: Vec<Iv> = resps.iter().filter_map(intervalo_da_questao).collect();
        let questoes = rotina::unir_com_ponte(&q, PONTE_QUESTOES);
        let mut foco = Vec::new();
        let mut pausas = Vec::new();
        for b in blocos.iter().filter(|b| b.estudo()) {
            foco.extend(b.trechos(t));
            let fim = b.fim.unwrap_or(t);
            pausas.extend(b.pausas.iter().map(|p| (p.ini, p.fim.unwrap_or(fim).min(fim))));
        }
        let foco = rotina::unir(&foco);
        let pausas = rotina::unir(&pausas);
        let mut tudo = questoes.clone();
        tudo.extend(foco.iter().copied());
        let estudo = rotina::subtrair(&rotina::unir(&tudo), &pausas);
        Ok(Dados { blocos, resps, estudo, foco, questoes, agora: t })
    }

    /// Dia da primeira atividade registrada (resposta ou bloco).
    fn primeiro_dia(&self, d: &Dados) -> NaiveDate {
        let t0 = d.resps.first().map(|r| r.t).into_iter().chain(d.blocos.first().map(|b| b.inicio)).min().unwrap_or(d.agora);
        dia_de(t0)
    }

    fn nomes_disciplinas(&self, concurso: Option<&str>) -> HashMap<String, String> {
        let mut m = HashMap::new();
        if let Some(cc) = concurso.and_then(|c| self.concurso(c).ok()) {
            for d in &cc.disc {
                m.insert(d.id.clone(), d.nome.clone());
            }
        }
        m
    }

    fn concurso_do(&self, usuario: i64, concurso: Option<&str>) -> Option<String> {
        concurso.map(String::from).or_else(|| self.usuario(usuario).ok().and_then(|u| u.concurso_ativo))
    }

    fn pontos_rating(&self, usuario: i64, concurso: &str) -> Result<Vec<(i64, f64)>> {
        let mut st = self.c.prepare(
            "SELECT h.t, h.rating FROM historico_rating h WHERE h.usuario = ?1 AND h.concurso = ?2
             AND NOT EXISTS (SELECT 1 FROM sessoes s WHERE s.id = h.sessao AND s.descartada IS NOT NULL) ORDER BY h.t",
        )?;
        let v = st.query_map(params![usuario, concurso], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Relatório de um período. `data` = um dia dentro do período ("AAAA-MM-DD"; hoje se vazio).
    pub fn relatorio_periodo(&self, usuario: i64, concurso: Option<&str>, tipo: &str, n: i64, data: Option<&str>) -> Result<Value> {
        let d = self.dados_rotina(usuario)?;
        let hoje = dia_de(d.agora);
        let r = match data.and_then(|s| NaiveDate::parse_from_str(s.get(..10).unwrap_or(s), "%Y-%m-%d").ok()) {
            Some(x) => x,
            None => hoje,
        };
        let j = janela(tipo, n, r, self.primeiro_dia(&d))?;
        let conc = self.concurso_do(usuario, concurso);
        let nomes = self.nomes_disciplinas(conc.as_deref());
        let mut out = periodo(&d, &j, &nomes);
        out["periodo"] = j.json();
        // comparação com o período anterior (até o mesmo ponto, se este ainda não acabou)
        if let Some(a) = anterior(&j) {
            let min_ant = rotina::total(&rotina::cortar(&d.estudo, a.ini, a.fim)) as f64 / MIN as f64;
            let em_andamento = d.agora >= j.ini && d.agora < j.fim;
            let ate_mesmo_ponto = em_andamento.then(|| {
                let corte = a.ini + (d.agora - j.ini);
                rotina::total(&rotina::cortar(&d.estudo, a.ini, corte.min(a.fim))) as f64 / MIN as f64
            });
            let q_ant = d.resps.iter().filter(|x| x.t >= a.ini && x.t < a.fim && (x.resposta.is_some() || x.y.is_some())).count();
            out["anterior"] = json!({"periodo": a.json(), "estudo_min": min_ant, "ate_mesmo_ponto_min": ate_mesmo_ponto, "questoes": q_ant});
        }
        out["em_andamento"] = json!(d.agora >= j.ini && d.agora < j.fim);
        // o resultado real: rating no período
        if let Some(c) = conc.as_deref() {
            out["rating"] = rating_no_periodo(&self.pontos_rating(usuario, c)?, &j, c);
        }
        // acerto acima do esperado (resíduo médio das inéditas no período)
        let itens = self.itens()?;
        let p = previsoes(&d.resps, &itens);
        let res: Vec<(f64, f64)> = d.resps.iter().zip(&p).filter(|(x, _)| x.primeira && x.t >= j.ini && x.t < j.fim)
            .filter_map(|(x, p)| Some((x.y?, (*p)?))).collect();
        if !res.is_empty() {
            let n = res.len() as f64;
            let m = res.iter().map(|(y, p)| y - p).sum::<f64>() / n;
            let ep = (res.iter().map(|(_, p)| p * (1.0 - p)).sum::<f64>()).sqrt() / n;
            out["questoes"]["acima_do_esperado"] = json!({"n": res.len(), "media": m, "ep": ep,
                "esperado": res.iter().map(|(_, p)| p).sum::<f64>() / n, "real": res.iter().map(|(y, _)| y).sum::<f64>() / n});
            // por disciplina (com o resíduo)
            let mut por: HashMap<String, (usize, f64, f64)> = HashMap::new();
            for (x, p) in d.resps.iter().zip(&p).filter(|(x, _)| x.primeira && x.t >= j.ini && x.t < j.fim) {
                let (Some(y), Some(p)) = (x.y, *p) else { continue };
                let disc = itens.get(&x.questao).and_then(|it| it.disciplina.clone()).unwrap_or_else(|| "?".into());
                let e = por.entry(disc).or_default();
                e.0 += 1;
                e.1 += y;
                e.2 += y - p;
            }
            let mut v: Vec<Value> = por.into_iter().map(|(k, (n, s, r))| json!({"disciplina": k, "nome": nomes.get(&k).cloned().unwrap_or(k.clone()),
                "n": n, "acerto": s / n as f64, "acima": r / n as f64})).collect();
            v.sort_by(|a, b| b["n"].as_u64().cmp(&a["n"].as_u64()));
            out["questoes"]["ineditas_por_disciplina"] = json!(v);
        }
        out["destaques"] = json!(destaques(&out));
        out["versao"] = crate::versao();
        Ok(out)
    }

    /// Resumo da tela do Foco: hoje, a linha do tempo de hoje e os últimos 7 dias.
    pub fn resumo_foco(&self, usuario: i64, concurso: Option<&str>, t: i64) -> Result<Value> {
        let d = self.dados_rotina(usuario)?;
        let hoje = dia_de(t);
        let j = Janela::nova("dia", hoje, hoje);
        let mut por_tipo = serde_json::Map::new();
        let mut blocos = 0;
        for b in d.blocos.iter().filter(|b| b.inicio >= j.ini && b.inicio < j.fim) {
            let min = b.foco_ate(t) as f64 / MIN as f64;
            let v = por_tipo.get(&b.tipo).and_then(|x| x.as_f64()).unwrap_or(0.0) + min;
            por_tipo.insert(b.tipo.clone(), json!(v));
            if b.estudo() && !b.aberto() && b.estado != "abandonado" {
                blocos += 1;
            }
        }
        let dias: Vec<Value> = (0..7).rev().map(|k| {
            let dd = hoje - Duration::days(k);
            let jj = Janela::nova("dia", dd, dd);
            json!({"data": dd.to_string(), "rotulo": DIAS_CURTOS[dd.weekday().num_days_from_monday() as usize],
                   "min": rotina::total(&rotina::cortar(&d.estudo, jj.ini, jj.fim)) as f64 / MIN as f64})
        }).collect();
        let estudo_hoje = rotina::total(&rotina::cortar(&d.estudo, j.ini, j.fim)) as f64 / MIN as f64;
        // disciplinas do edital, com a espécie de árvore de cada uma (a ordem do edital)
        let conc = self.concurso_do(usuario, concurso);
        let disciplinas: Vec<Value> = conc.as_deref().and_then(|c| self.concurso(c).ok()).map(|cc| cc.disc.iter().enumerate()
            .map(|(k, d)| json!({"id": d.id, "nome": d.nome, "especie": crate::foco::ESPECIES[k % crate::foco::ESPECIES.len()]})).collect()).unwrap_or_default();
        Ok(json!({"hoje": por_tipo, "blocos": blocos, "estudo_hoje_min": estudo_hoje, "dias": dias,
                  "linha": linha_do_tempo(&d, &j), "disciplinas": disciplinas, "concurso": conc, "agora": t}))
    }

    /// O bosque: uma árvore por bloco de estudo, no período (ou tudo).
    pub fn bosque(&self, usuario: i64, concurso: Option<&str>, ini: Option<i64>, fim: Option<i64>) -> Result<Value> {
        let t = agora();
        let conc = self.concurso_do(usuario, concurso);
        let nomes = self.nomes_disciplinas(conc.as_deref());
        let blocos = self.foco_blocos(usuario, ini.unwrap_or(0), fim.unwrap_or(i64::MAX))?;
        let arvores: Vec<Value> = blocos.iter().filter(|b| b.estudo() && !b.aberto()).map(|b| arvore_json(b, t, &nomes)).collect();
        let vivas = arvores.iter().filter(|a| a["seca"] != json!(true)).count();
        Ok(json!({"arvores": arvores, "vivas": vivas, "secas": arvores.len() - vivas}))
    }

    /// O que funciona para você (D-054): resíduo do modelo por condição de estudo.
    pub fn descobertas(&self, usuario: i64, concurso: Option<&str>) -> Result<Value> {
        let d = self.dados_rotina(usuario)?;
        let itens = self.itens()?;
        let p = previsoes(&d.resps, &itens);
        let conc = self.concurso_do(usuario, concurso);
        let rating = match conc.as_deref() {
            Some(c) => self.pontos_rating(usuario, c)?,
            None => vec![],
        };
        Ok(descobrir(&d, &p, &rating))
    }
}

fn arvore_json(b: &Bloco, t: i64, nomes: &HashMap<String, String>) -> Value {
    let mut a = b.arvore(t);
    a["id"] = json!(b.id);
    a["inicio"] = json!(b.inicio);
    a["min"] = json!(b.foco_ms as f64 / MIN as f64);
    a["tipo"] = json!(b.tipo);
    a["estado"] = json!(b.estado);
    a["disciplina"] = json!(b.disciplina.as_ref().map(|x| nomes.get(x).cloned().unwrap_or(x.clone())));
    a["intencao"] = json!(b.intencao);
    a
}

// ---------------------------------------------------------------------------- um período

/// Corta os intervalos em pedaços de no máximo uma hora local e chama `f(início, ms, data/hora local)`.
fn por_hora(ivs: &[Iv], mut f: impl FnMut(i64, i64, &chrono::DateTime<Local>)) {
    for &(a, b) in ivs {
        let mut x = a;
        while x < b {
            let l = local(x);
            let prox = x + (HORA - (l.minute() as i64 * MIN + l.second() as i64 * 1000 + l.timestamp_subsec_millis() as i64));
            let y = prox.min(b).max(x + 1);
            f(x, y - x, &l);
            x = y;
        }
    }
}

fn periodo(d: &Dados, j: &Janela, nomes: &HashMap<String, String>) -> Value {
    let est = rotina::cortar(&d.estudo, j.ini, j.fim);
    let total_ms = rotina::total(&est);
    let mut horas = [0i64; 24];
    let mut semana = [0i64; 7];
    let mut por_dia: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    let mut primeiro_ultimo: BTreeMap<NaiveDate, (i64, i64)> = BTreeMap::new();
    por_hora(&est, |x, ms, l| {
        horas[l.hour() as usize] += ms;
        semana[l.weekday().num_days_from_monday() as usize] += ms;
        let dd = l.date_naive();
        *por_dia.entry(dd).or_default() += ms;
        let e = primeiro_ultimo.entry(dd).or_insert((x, x + ms));
        e.0 = e.0.min(x);
        e.1 = e.1.max(x + ms);
    });
    let hoje = dia_de(d.agora);
    let ate = j.d1.min(hoje);
    let dias_decorridos = if ate < j.d0 { 0 } else { (ate - j.d0).num_days() + 1 };
    let estudados: Vec<(&NaiveDate, &i64)> = por_dia.iter().filter(|(_, ms)| **ms >= DIA_ESTUDADO).collect();
    let melhor = por_dia.iter().max_by_key(|(_, ms)| **ms).map(|(dd, ms)| json!({"data": dd.to_string(), "min": *ms as f64 / MIN as f64,
        "rotulo": format!("{}, {}", DIAS_SEMANA[dd.weekday().num_days_from_monday() as usize], data_txt(*dd))}));
    // série: por hora (dia), por dia (até ~3 meses) ou por mês
    let (unidade, serie): (&str, Vec<Value>) = if j.tipo == "dia" {
        ("hora", (0..24).map(|h| json!({"rotulo": format!("{h}h"), "min": horas[h] as f64 / MIN as f64})).collect())
    } else if j.dias() <= 93 {
        let mut v = Vec::new();
        let mut x = j.d0;
        while x <= j.d1 {
            let rot = if j.dias() <= 7 { DIAS_CURTOS[x.weekday().num_days_from_monday() as usize].to_string() } else { format!("{}/{}", x.day(), x.month()) };
            v.push(json!({"data": x.to_string(), "rotulo": rot, "min": *por_dia.get(&x).unwrap_or(&0) as f64 / MIN as f64, "futuro": x > hoje}));
            x = prox_dia(x);
        }
        ("dia", v)
    } else {
        let mut m: BTreeMap<(i32, u32), i64> = BTreeMap::new();
        let mut x = primeiro_do_mes(j.d0);
        while x <= j.d1 {
            m.insert((x.year(), x.month()), 0);
            x = prox_dia(ultimo_do_mes(x));
        }
        for (dd, ms) in &por_dia {
            *m.entry((dd.year(), dd.month())).or_default() += ms;
        }
        let varios_anos = j.d0.year() != j.d1.year();
        ("mes", m.into_iter().map(|((y, mo), ms)| json!({"rotulo": if varios_anos { format!("{}/{}", MESES_CURTOS[mo as usize - 1], y % 100) } else { MESES_CURTOS[mo as usize - 1].to_string() },
            "data": format!("{y}-{mo:02}-01"), "min": ms as f64 / MIN as f64})).collect())
    };
    // calendário (mapa de calor) para mês, ano, tudo e períodos longos
    let calendario: Option<Vec<Value>> = (j.dias() >= 28).then(|| {
        let mut v = Vec::new();
        let mut x = j.d0;
        while x <= j.d1 {
            v.push(json!([x.to_string(), *por_dia.get(&x).unwrap_or(&0) as f64 / MIN as f64]));
            x = prox_dia(x);
        }
        v
    });
    // partes do dia
    let partes: Vec<Value> = PARTES.iter().map(|(id, nome, a, b)| {
        let ms: i64 = horas[*a as usize..*b as usize].iter().sum();
        json!({"id": id, "nome": nome, "min": ms as f64 / MIN as f64, "fracao": if total_ms > 0 { ms as f64 / total_ms as f64 } else { 0.0 }})
    }).collect();
    let pico = (total_ms > 0).then(|| (0..24).max_by_key(|&h| horas[h]).unwrap());
    // rotina: começo e fim típicos, episódios
    let inicios: Vec<f64> = estudados.iter().filter_map(|(dd, _)| primeiro_ultimo.get(dd)).map(|(a, _)| { let l = local(*a); (l.hour() * 60 + l.minute()) as f64 }).collect();
    let fins: Vec<f64> = estudados.iter().filter_map(|(dd, _)| primeiro_ultimo.get(dd)).map(|(_, b)| { let l = local(*b - 1); (l.hour() * 60 + l.minute()) as f64 + 1.0 }).collect();
    let episodios = rotina::unir_com_ponte(&est, SEPARA_EPISODIO);
    let ep_dur: Vec<f64> = episodios.iter().map(|(a, b)| (b - a) as f64 / MIN as f64).collect();
    let trechos_estudo: Vec<f64> = est.iter().map(|(a, b)| (b - a) as f64 / MIN as f64).collect();
    let maior_trecho = est.iter().max_by_key(|(a, b)| b - a).map(|(a, b)| json!({"min": (b - a) as f64 / MIN as f64, "inicio": a,
        "rotulo": format!("{}, {}", DIAS_SEMANA[local(*a).weekday().num_days_from_monday() as usize], hhmm((local(*a).hour() * 60 + local(*a).minute()) as f64))}));
    // foco: blocos que começaram no período
    let blocos: Vec<&Bloco> = d.blocos.iter().filter(|b| b.inicio >= j.ini && b.inicio < j.fim).collect();
    let estudo_b: Vec<&&Bloco> = blocos.iter().filter(|b| b.estudo()).collect();
    let conta = |e: &str| estudo_b.iter().filter(|b| b.estado == e).count();
    let foco_ms: i64 = estudo_b.iter().map(|b| if b.aberto() { b.foco_ate(d.agora) } else { b.foco_ms }).sum();
    let mut motivos: BTreeMap<String, (usize, i64)> = BTreeMap::new();
    let mut n_pausas = 0usize;
    let mut pausa_ms = 0i64;
    let mut trechos_foco: Vec<i64> = Vec::new();
    for b in &estudo_b {
        let fim = b.fim.unwrap_or(d.agora);
        for p in &b.pausas {
            let ms = (p.fim.unwrap_or(fim).min(fim) - p.ini).max(0);
            n_pausas += 1;
            pausa_ms += ms;
            let e = motivos.entry(p.motivo.clone()).or_default();
            e.0 += 1;
            e.1 += ms;
        }
        trechos_foco.extend(b.trechos(d.agora).iter().map(|(a, z)| z - a));
    }
    let mut motivos: Vec<Value> = motivos.into_iter().map(|(m, (n, ms))| json!({"motivo": m, "n": n, "min": ms as f64 / MIN as f64})).collect();
    motivos.sort_by(|a, b| b["min"].as_f64().partial_cmp(&a["min"].as_f64()).unwrap_or(std::cmp::Ordering::Equal));
    let foco_h = foco_ms as f64 / HORA as f64;
    let longos: i64 = trechos_foco.iter().filter(|&&x| x >= TRECHO_LONGO).sum();
    let notas: Vec<i64> = estudo_b.iter().filter_map(|b| b.nota).collect();
    let distracoes: i64 = estudo_b.iter().map(|b| b.distracoes).sum();
    let planejados: Vec<&&&Bloco> = estudo_b.iter().filter(|b| b.tipo == "pomodoro" && b.planejado_ms.is_some() && !b.aberto()).collect();
    let cumpridos = planejados.iter().filter(|b| b.estado == "concluido").count();
    let mut por_disc: BTreeMap<String, i64> = BTreeMap::new();
    for b in &estudo_b {
        *por_disc.entry(b.disciplina.clone().unwrap_or_default()).or_default() += b.foco_ms.max(if b.aberto() { b.foco_ate(d.agora) } else { 0 });
    }
    let mut por_disc: Vec<Value> = por_disc.into_iter().map(|(k, ms)| json!({"disciplina": k, "nome": if k.is_empty() { "Sem disciplina".to_string() } else { nomes.get(&k).cloned().unwrap_or(k.clone()) }, "min": ms as f64 / MIN as f64})).collect();
    por_disc.sort_by(|a, b| b["min"].as_f64().partial_cmp(&a["min"].as_f64()).unwrap_or(std::cmp::Ordering::Equal));
    // questões no período
    let qs: Vec<&Resp> = d.resps.iter().filter(|r| r.t >= j.ini && r.t < j.fim && (r.resposta.is_some() || r.y.is_some())).collect();
    let ys: Vec<f64> = qs.iter().filter_map(|r| r.y).collect();
    let tempos: Vec<f64> = qs.iter().filter_map(|r| r.ms).filter(|&m| m > 0 && m < 30 * MIN).map(|m| m as f64 / 1000.0).collect();
    let q_foco = qs.iter().filter(|r| rotina::contendo(&d.foco, r.t - 1).is_some()).count();
    let ineditas: Vec<f64> = qs.iter().filter(|r| r.primeira).filter_map(|r| r.y).collect();
    // calma
    let calma = |tipo: &str| {
        let bs: Vec<&&Bloco> = blocos.iter().filter(|b| b.tipo == tipo).collect();
        let mut padroes: BTreeMap<String, usize> = BTreeMap::new();
        for b in &bs {
            if let Some(p) = b.extra.get("padrao").and_then(|x| x.as_str()) {
                *padroes.entry(p.to_string()).or_default() += 1;
            }
        }
        let hs: Vec<f64> = bs.iter().map(|b| { let l = local(b.inicio); (l.hour() * 60 + l.minute()) as f64 }).collect();
        json!({"sessoes": bs.len(), "min": bs.iter().map(|b| b.foco_ms).sum::<i64>() as f64 / MIN as f64,
               "dias": bs.iter().map(|b| dia_de(b.inicio)).collect::<std::collections::BTreeSet<_>>().len(),
               "padroes": padroes, "horario_tipico": rotina::mediana(&hs).map(hhmm)})
    };
    let arvores: Vec<Value> = estudo_b.iter().filter(|b| !b.aberto()).map(|b| arvore_json(b, d.agora, nomes)).collect();
    let mut out = json!({
        "estudo": {
            "min": total_ms as f64 / MIN as f64,
            "foco_min": rotina::total(&rotina::cortar(&d.foco, j.ini, j.fim)) as f64 / MIN as f64,
            "questoes_fora_do_foco_min": rotina::total(&rotina::subtrair(&rotina::cortar(&d.questoes, j.ini, j.fim), &rotina::cortar(&d.foco, j.ini, j.fim))) as f64 / MIN as f64,
            "dias_estudados": estudados.len(), "dias_decorridos": dias_decorridos,
            "constancia": if dias_decorridos > 0 { estudados.len() as f64 / dias_decorridos as f64 } else { 0.0 },
            "media_por_dia_estudado_min": if estudados.is_empty() { 0.0 } else { estudados.iter().map(|(_, ms)| **ms).sum::<i64>() as f64 / MIN as f64 / estudados.len() as f64 },
            "media_por_dia_min": if dias_decorridos > 0 { total_ms as f64 / MIN as f64 / dias_decorridos as f64 } else { 0.0 },
            "melhor_dia": melhor,
        },
        "serie": {"unidade": unidade, "pontos": serie},
        "calendario": calendario,
        "horas": horas.iter().map(|ms| *ms as f64 / MIN as f64).collect::<Vec<_>>(),
        "semana": DIAS_CURTOS.iter().enumerate().map(|(k, n)| json!({"rotulo": n, "min": semana[k] as f64 / MIN as f64})).collect::<Vec<_>>(),
        "partes": partes,
        "pico_hora": pico,
        "rotina": {
            "inicio_tipico": rotina::mediana(&inicios).map(hhmm),
            "fim_tipico": rotina::mediana(&fins).map(hhmm),
            "episodios": episodios.len(),
            "episodios_por_dia": if estudados.is_empty() { 0.0 } else { episodios.len() as f64 / estudados.len() as f64 },
            "episodio_mediano_min": rotina::mediana(&ep_dur),
            "trecho_mediano_min": rotina::mediana(&trechos_estudo),
            "maior_trecho": maior_trecho,
        },
        "foco": {
            "blocos": estudo_b.len(), "concluidos": conta("concluido"), "interrompidos": conta("interrompido"), "abandonados": conta("abandonado"),
            "abertos": conta("aberto"),
            "pomodoros": estudo_b.iter().filter(|b| b.tipo == "pomodoro").count(), "livres": estudo_b.iter().filter(|b| b.tipo == "livre").count(),
            "min": foco_ms as f64 / MIN as f64,
            "planejados": planejados.len(), "cumpridos": cumpridos,
            "pausas": {"n": n_pausas, "min": pausa_ms as f64 / MIN as f64, "por_hora": if foco_h > 0.05 { Some(n_pausas as f64 / foco_h) } else { None }, "motivos": motivos},
            "trecho_mediano_min": rotina::mediana(&trechos_foco.iter().map(|x| *x as f64 / MIN as f64).collect::<Vec<_>>()),
            "maior_trecho_min": trechos_foco.iter().max().map(|x| *x as f64 / MIN as f64),
            "fracao_trechos_longos": if foco_ms > 0 { Some(longos as f64 / trechos_foco.iter().sum::<i64>().max(1) as f64) } else { None },
            "distracoes": distracoes, "distracoes_por_hora": if foco_h > 0.05 { Some(distracoes as f64 / foco_h) } else { None },
            "nota_media": if notas.is_empty() { None } else { Some(notas.iter().sum::<i64>() as f64 / notas.len() as f64) },
            "notas": (1..=5).map(|k| notas.iter().filter(|&&x| x == k).count()).collect::<Vec<_>>(),
            "por_disciplina": por_disc,
        },
        "questoes": {
            "n": qs.len(), "acerto": if ys.is_empty() { None } else { Some(ys.iter().sum::<f64>() / ys.len() as f64) },
            "ineditas": ineditas.len(), "acerto_ineditas": if ineditas.is_empty() { None } else { Some(ineditas.iter().sum::<f64>() / ineditas.len() as f64) },
            "tempo_mediano_s": rotina::mediana(&tempos), "no_foco": q_foco,
        },
        "calma": {"respiracao": calma("respiracao"), "meditacao": calma("meditacao")},
        "bosque": arvores,
    });
    if j.tipo == "dia" {
        out["linha"] = linha_do_tempo(d, j);
    }
    out
}

/// A linha do tempo de um dia: trechos de estudo, blocos (com pausas e motivos), questões e calma.
fn linha_do_tempo(d: &Dados, j: &Janela) -> Value {
    let iv = |v: &[Iv]| -> Vec<Value> { rotina::cortar(v, j.ini, j.fim).iter().map(|(a, b)| json!([a, b])).collect() };
    let blocos: Vec<Value> = d.blocos.iter().filter(|b| b.inicio < j.fim && b.fim.unwrap_or(d.agora) > j.ini).map(|b| {
        json!({"id": b.id, "tipo": b.tipo, "inicio": b.inicio, "fim": b.fim.unwrap_or(d.agora), "estado": b.estado, "disciplina": b.disciplina,
               "foco_ms": if b.aberto() { b.foco_ate(d.agora) } else { b.foco_ms }, "nota": b.nota, "distracoes": b.distracoes,
               "pausas": b.pausas.iter().map(|p| json!({"ini": p.ini, "fim": p.fim.unwrap_or(b.fim.unwrap_or(d.agora)), "motivo": p.motivo})).collect::<Vec<_>>()})
    }).collect();
    json!({"ini": j.ini, "fim": j.fim, "estudo": iv(&d.estudo), "questoes": iv(&d.questoes), "blocos": blocos})
}

fn rating_no_periodo(pts: &[(i64, f64)], j: &Janela, concurso: &str) -> Value {
    if pts.is_empty() {
        return json!({"concurso": concurso, "pontos": []});
    }
    let antes = pts.iter().rev().find(|(t, _)| *t < j.ini).map(|x| x.1);
    let dentro: Vec<&(i64, f64)> = pts.iter().filter(|(t, _)| *t >= j.ini && *t < j.fim).collect();
    let ini = antes.or_else(|| dentro.first().map(|x| x.1));
    let fim = dentro.last().map(|x| x.1).or(antes);
    let faixa = |r: Option<f64>| r.map(|r| summa_motor::liga::faixa_de_rating(r).rotulo);
    json!({"concurso": concurso, "inicio": ini, "fim": fim, "delta": match (ini, fim) { (Some(a), Some(b)) => Some(b - a), _ => None },
           "faixa_inicio": faixa(ini), "faixa_fim": faixa(fim), "partidas": dentro.len(),
           "maximo": dentro.iter().map(|x| x.1).fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x)))),
           "pontos": dentro.iter().map(|(t, r)| json!([t, r])).collect::<Vec<_>>()})
}

/// Frases curtas com o que mais chama a atenção no período (o painel e a retrospectiva usam).
fn destaques(r: &Value) -> Vec<String> {
    let mut v = Vec::new();
    let f = |x: &Value| x.as_f64().unwrap_or(0.0);
    let min = f(&r["estudo"]["min"]);
    if min < 1.0 {
        v.push("Nenhum minuto de estudo registrado neste período.".to_string());
        return v;
    }
    let mut frase = format!("Você estudou {}", fmt_min(min));
    if let Some(a) = r.get("anterior") {
        let (base, rot) = match a["ate_mesmo_ponto_min"].as_f64() {
            Some(x) => (x, "que o período anterior até o mesmo ponto"),
            None => (f(&a["estudo_min"]), "que o período anterior"),
        };
        let dif = min - base;
        if base >= 1.0 && dif.abs() >= 5.0 {
            frase.push_str(&format!(", {} {} {rot}", fmt_min(dif.abs()), if dif > 0.0 { "a mais" } else { "a menos" }));
        }
    }
    v.push(frase + ".");
    if r["periodo"]["tipo"] != "dia" {
        if let Some(m) = r["estudo"]["melhor_dia"].as_object() {
            v.push(format!("Melhor dia: {} ({}).", m["rotulo"].as_str().unwrap_or(""), fmt_min(m["min"].as_f64().unwrap_or(0.0))));
        }
    }
    if let Some(p) = r["partes"].as_array().and_then(|ps| ps.iter().max_by(|a, b| f(&a["min"]).partial_cmp(&f(&b["min"])).unwrap())) {
        let mut s = format!("Você estudou mais {} ({:.0}% do tempo)", p["nome"].as_str().unwrap_or(""), f(&p["fracao"]) * 100.0);
        if let Some(h) = r["pico_hora"].as_u64() {
            s.push_str(&format!("; a hora mais estudada foi das {h}h às {}h", (h + 1) % 24));
        }
        v.push(s + ".");
    }
    if let Some(t) = r["rotina"]["maior_trecho"].as_object() {
        if t["min"].as_f64().unwrap_or(0.0) >= 15.0 {
            v.push(format!("Maior trecho sem parar: {} ({}).", fmt_min(t["min"].as_f64().unwrap_or(0.0)), t["rotulo"].as_str().unwrap_or("")));
        }
    }
    if let Some(fr) = r["foco"]["fracao_trechos_longos"].as_f64() {
        v.push(format!("{:.0}% do seu foco foi em trechos de 25 min ou mais sem pausa.", fr * 100.0));
    }
    let pz = &r["foco"]["pausas"];
    if pz["n"].as_u64().unwrap_or(0) > 0 {
        let mot = pz["motivos"].as_array().and_then(|m| m.first()).and_then(|m| m["motivo"].as_str()).unwrap_or("");
        v.push(format!("{} pausa{} ({} no total); o que mais parou você: {mot}.", pz["n"], if pz["n"] == 1 { "" } else { "s" }, fmt_min(f(&pz["min"]))));
    }
    let q = &r["questoes"];
    if q["n"].as_u64().unwrap_or(0) > 0 {
        let mut s = format!("{} questões", q["n"]);
        if let Some(a) = q["acerto"].as_f64() {
            s.push_str(&format!(", {:.0}% de acerto", a * 100.0));
        }
        if let Some(m) = q["acima_do_esperado"]["media"].as_f64() {
            if q["acima_do_esperado"]["n"].as_u64().unwrap_or(0) >= 20 {
                s.push_str(&format!(", {} p.p. {} do que o modelo esperava nas inéditas", dec1((m * 100.0).abs()), if m >= 0.0 { "acima" } else { "abaixo" }));
            }
        }
        v.push(s + ".");
    }
    if let (Some(a), Some(b)) = (r["rating"]["inicio"].as_f64(), r["rating"]["fim"].as_f64()) {
        if r["rating"]["partidas"].as_u64().unwrap_or(0) > 0 {
            let fa = r["rating"]["faixa_inicio"].as_str().unwrap_or("");
            let fb = r["rating"]["faixa_fim"].as_str().unwrap_or("");
            let faixas = if fa != fb { format!(", {fa} → {fb}") } else { format!(", {fb}") };
            v.push(format!("Rating: {:.0} → {:.0} ({:+.0}){faixas}.", a, b, b - a));
        }
    }
    let arv = r["bosque"].as_array().map_or(0, |a| a.iter().filter(|x| x["seca"] != json!(true)).count());
    if arv > 0 {
        v.push(format!("{arv} árvore{} plantada{} no bosque.", if arv == 1 { "" } else { "s" }, if arv == 1 { "" } else { "s" }));
    }
    v
}

// ---------------------------------------------------------------------------- descobertas

fn efeito_json(id: &str, titulo: &str, explica: &str, e: Option<rotina::Efeito>, n_grupo: usize) -> Value {
    match e {
        Some(e) => json!({"id": id, "titulo": titulo, "explica": explica, "n": e.n, "n_resto": e.n_resto, "efeito": e.efeito, "bruto": e.bruto,
                          "baixo": e.baixo, "alto": e.alto, "veredito": e.veredito}),
        None => json!({"id": id, "titulo": titulo, "explica": explica, "n": n_grupo, "min": rotina::MIN_EFEITO, "veredito": "medindo"}),
    }
}

/// As descobertas a partir dos dados e das previsões prequenciais (`p[k]` da resposta `k`).
pub fn descobrir(d: &Dados, p: &[Option<f64>], rating: &[(i64, f64)]) -> Value {
    // respostas inéditas com previsão (o resíduo só é limpo na primeira vez)
    let base: Vec<(usize, f64, f64)> = d.resps.iter().enumerate().filter(|(_, r)| r.primeira)
        .filter_map(|(k, r)| Some((k, r.y?, p.get(k).copied().flatten()?))).collect();
    let n_total = base.len();
    let separa = |f: &dyn Fn(&Resp) -> Option<bool>| -> (Vec<(f64, f64)>, Vec<(f64, f64)>) {
        let (mut g, mut r) = (Vec::new(), Vec::new());
        for &(k, y, pp) in &base {
            match f(&d.resps[k]) {
                Some(true) => g.push((y, pp)),
                Some(false) => r.push((y, pp)),
                None => {}
            }
        }
        (g, r)
    };
    let mut itens: Vec<Value> = Vec::new();
    // 1. parte do dia
    let mut partes = Vec::new();
    for (id, nome, a, b) in PARTES {
        let (g, r) = separa(&|x: &Resp| { let h = local(x.t).hour(); Some(h >= a && h < b) });
        let n = g.len();
        partes.push(efeito_json(&format!("parte-{id}"), &format!("Estudando {nome}"),
            &format!("Respostas inéditas dadas {nome} ({a}h–{b}h) contra as das outras horas."), rotina::efeito(&g, &r), n));
    }
    // episódios e minutos de estudo no dia antes de cada resposta
    let episodios = rotina::unir_com_ponte(&d.estudo, SEPARA_EPISODIO);
    let no_episodio = |t: i64| -> Option<i64> { rotina::contendo(&episodios, t - 1).map(|(a, _)| t - a) };
    let estudo_no_dia_antes = |t: i64| -> i64 { let ini = meia_noite(dia_de(t)); rotina::total(&rotina::cortar(&d.estudo, ini, t)) };
    // 2. cansaço dentro do episódio
    let pos = [("inicio", "Nos primeiros 30 min de estudo seguido", 0, 30), ("meio", "Entre 30 min e 1 h 30 de estudo seguido", 30, 90), ("longe", "Depois de 1 h 30 de estudo seguido", 90, i64::MAX / MIN)];
    let mut cansaco = Vec::new();
    for (id, titulo, a, b) in pos {
        let (g, r) = separa(&|x: &Resp| no_episodio(x.t).map(|m| m >= a * MIN && m < b.saturating_mul(MIN)));
        let n = g.len();
        cansaco.push(efeito_json(&format!("episodio-{id}"), titulo,
            "Minutos desde o começo do episódio de estudo (estudo separado por mais de 30 min é outro episódio).", rotina::efeito(&g, &r), n));
    }
    // 3. dia longo: depois de 3 h de estudo no mesmo dia
    {
        let (g, r) = separa(&|x: &Resp| Some(estudo_no_dia_antes(x.t) >= 3 * HORA));
        let n = g.len();
        cansaco.push(efeito_json("dia-3h", "Depois de 3 h de estudo no mesmo dia",
            "Respostas dadas quando o dia já somava 3 h ou mais de estudo, contra as de antes disso.", rotina::efeito(&g, &r), n));
    }
    // 4. dentro de um bloco de foco
    {
        let (g, r) = separa(&|x: &Resp| Some(rotina::contendo(&d.foco, x.t - 1).is_some()));
        let n = g.len();
        itens.push(efeito_json("no-foco", "Com o relógio do Foco ligado",
            "Respostas dadas durante um bloco de foco (Pomodoro ou livre, fora das pausas), contra as dadas sem ele.", rotina::efeito(&g, &r), n));
    }
    // 5. depois de respirar ou meditar (até 1 h)
    {
        let mut calma: Vec<Iv> = d.blocos.iter().filter(|b| !b.estudo() && b.foco_ms >= 2 * MIN).filter_map(|b| b.fim.map(|f| (f, f + HORA))).collect();
        calma = rotina::unir(&calma);
        let (g, r) = separa(&|x: &Resp| Some(rotina::contendo(&calma, x.t).is_some()));
        let n = g.len();
        itens.push(efeito_json("depois-calma", "Até 1 h depois de respirar ou meditar",
            "Respostas dadas até uma hora depois de uma respiração ou meditação de 2 min ou mais, contra as outras. Não é experimento: quem respira antes pode ser quem já está num dia bom.", rotina::efeito(&g, &r), n));
    }
    // 6. a nota que você dá ao seu foco acerta?
    {
        let nota_de = |t: i64| -> Option<i64> {
            d.blocos.iter().filter(|b| b.estudo() && b.inicio < t && b.fim.map_or(false, |f| f >= t)).find_map(|b| b.nota)
        };
        let (g, r) = separa(&|x: &Resp| nota_de(x.t).map(|n| n >= 4));
        let n = g.len();
        itens.push(efeito_json("nota-alta", "Blocos em que você deu nota 4 ou 5 ao foco",
            "Respostas em blocos que você avaliou com 4 ou 5, contra as de blocos com 1 a 3. Diz se a sua sensação de foco acompanha o acerto.", rotina::efeito(&g, &r), n));
    }
    // 7. pressa: resposta bem mais rápida que o seu normal
    {
        let tempos: Vec<f64> = d.resps.iter().filter_map(|r| r.ms).filter(|&m| m > 0 && m < 30 * MIN).map(|m| m as f64).collect();
        if let Some(med) = rotina::mediana(&tempos) {
            let (g, r) = separa(&|x: &Resp| x.ms.filter(|&m| m > 0).map(|m| (m as f64) < 0.4 * med));
            let n = g.len();
            itens.push(efeito_json("pressa", "Respostas muito rápidas (menos de 40% do seu tempo típico)",
                &format!("Seu tempo típico por questão é {:.0} s; aqui, as respostas abaixo de {:.0} s contra as outras.", med / 1000.0, 0.4 * med / 1000.0),
                rotina::efeito(&g, &r), n));
        }
    }
    // melhor horário
    let melhor = partes.iter().filter(|x| x["veredito"] == "melhor").max_by(|a, b| a["efeito"].as_f64().partial_cmp(&b["efeito"].as_f64()).unwrap());
    let sugestao_hora = match melhor {
        Some(m) => {
            let sinal = |x: f64| format!("{}{}", if x >= 0.0 { "+" } else { "−" }, dec1(x.abs() * 100.0));
            format!("{}: {} p.p. de acerto acima do que o modelo espera (90%: {} a {}). Guarde esse horário para o que pesa mais: questões ranqueadas, simulado e assunto difícil.",
                m["titulo"].as_str().unwrap_or(""), sinal(m["efeito"].as_f64().unwrap_or(0.0)), sinal(m["baixo"].as_f64().unwrap_or(0.0)), sinal(m["alto"].as_f64().unwrap_or(0.0)))
        }
        None => format!("Ainda não há um horário claramente melhor ({n_total} respostas inéditas medidas). Diferenças de 5 p.p. aparecem com umas 300 respostas em cada parte do dia: continue estudando em horários variados e o Summa descobre."),
    };
    let longe = cansaco.iter().find(|x| x["id"] == "episodio-longe");
    let sugestao_pausa = match longe.and_then(|x| x["veredito"].as_str()) {
        Some("pior") => Some("Seu acerto cai depois de 1 h 30 de estudo seguido: faça uma pausa de verdade (levantar, água, janela) antes disso.".to_string()),
        Some("igual") => Some("Por enquanto, estudar mais de 1 h 30 seguida não derrubou seu acerto.".to_string()),
        _ => None,
    };
    // horas por semana × rating
    let semanas = horas_e_rating_por_semana(d, rating);
    json!({
        "n": n_total,
        "como_ler": "Cada número compara o seu acerto com o que o modelo esperava ANTES de você responder (ele já desconta a dificuldade de cada questão e o quanto você sabia naquele dia). +3 p.p. = naquela condição você acerta 3 pontos percentuais a mais do que o esperado. O número é puxado para zero quando há poucas respostas (encolhimento), e só vira \"melhor\" ou \"pior\" quando o intervalo de 90% inteiro fica de um lado do zero. São correlações da sua rotina, não experimentos: use como pista e confira com o tempo.",
        "partes_do_dia": partes,
        "cansaco": cansaco,
        "habitos": itens,
        "sugestao_horario": sugestao_hora,
        "sugestao_pausa": sugestao_pausa,
        "semanas": semanas,
    })
}

/// Horas de estudo de cada semana e quanto o rating andou nela; correlação com intervalo.
fn horas_e_rating_por_semana(d: &Dados, rating: &[(i64, f64)]) -> Value {
    if d.estudo.is_empty() {
        return json!({"pontos": [], "correlacao": null});
    }
    let hoje = dia_de(d.agora);
    let mut s0 = dia_de(d.estudo[0].0);
    s0 = s0 - Duration::days(s0.weekday().num_days_from_monday() as i64);
    let mut pontos = Vec::new();
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    while s0 <= hoje {
        let j = Janela::nova("semana", s0, s0 + Duration::days(6));
        let h = rotina::total(&rotina::cortar(&d.estudo, j.ini, j.fim)) as f64 / HORA as f64;
        let antes = rating.iter().rev().find(|(t, _)| *t < j.ini).map(|x| x.1);
        let fim = rating.iter().rev().find(|(t, _)| *t < j.fim).map(|x| x.1);
        let delta = match (antes, fim) { (Some(a), Some(b)) => Some(b - a), _ => None };
        if let Some(dl) = delta {
            if j.fim <= d.agora {
                xs.push(h);
                ys.push(dl);
            }
        }
        pontos.push(json!({"semana": s0.to_string(), "horas": h, "delta_rating": delta}));
        s0 = s0 + Duration::days(7);
    }
    let cor = rotina::correlacao(&xs, &ys).map(|(r, a, b)| json!({"r": r, "baixo": a, "alto": b, "n": xs.len(),
        "leitura": if a > 0.0 { "Nas suas semanas com mais horas, o rating subiu mais (correlação positiva clara)." }
                   else if b < 0.0 { "Nas suas semanas com mais horas, o rating subiu MENOS: vale olhar a qualidade das horas (pausas, cansaço, revisão)." }
                   else { "Ainda sem relação clara entre horas na semana e o rating (precisa de mais semanas, ou a qualidade das horas pesa mais que a quantidade)." }}));
    json!({"pontos": pontos, "correlacao": cor, "min_semanas": 6})
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn janelas_e_anteriores() {
        let r = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap(); // domingo
        let p = r;
        let s = janela("semana", 0, r, p).unwrap();
        assert_eq!(s.d0, NaiveDate::from_ymd_opt(2026, 11, 30).unwrap());
        assert_eq!(s.d1, r);
        assert_eq!(anterior(&s).unwrap().d0, NaiveDate::from_ymd_opt(2026, 11, 23).unwrap());
        let m = janela("mes", 0, NaiveDate::from_ymd_opt(2026, 3, 15).unwrap(), p).unwrap();
        assert_eq!((m.d0.day(), m.d1.day()), (1, 31));
        let ma = anterior(&m).unwrap();
        assert_eq!((ma.d0.month(), ma.d1.day()), (2, 28));
        let a = janela("ano", 0, r, p).unwrap();
        assert_eq!(a.dias(), 365);
        assert_eq!(anterior(&a).unwrap().d0.year(), 2025);
        let n = janela("dias", 30, r, p).unwrap();
        assert_eq!(n.dias(), 30);
        assert_eq!(anterior(&n).unwrap().d1, n.d0 - Duration::days(1));
        assert!(janela("seculo", 0, r, p).is_err());
        assert_eq!(fmt_min(125.0), "2 h 05");
        assert_eq!(fmt_min(45.2), "45 min");
    }
}
