//! O concurso como dado ("spec"). O código nunca conhece um concurso pelo nome:
//! tudo o que muda de um concurso para outro (disciplinas, pesos, formato, pontuação
//! da banca, mínimos, eliminatórias, nota de corte) mora no JSON da spec.
//!
//! Formato compatível com as specs do site Órbita (`dados/concursos/*.json`).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

fn um() -> f64 {
    1.0
}
fn cinco() -> u32 {
    5
}
fn me() -> String {
    "me".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Formato {
    /// "me" (múltipla escolha), "ce" (certo/errado), "disc" (discursiva), "red" (redação)
    #[serde(default = "me")]
    pub tipo: String,
    #[serde(default = "cinco")]
    pub alternativas: u32,
}
impl Default for Formato {
    fn default() -> Self {
        Formato { tipo: me(), alternativas: 5 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pontuacao {
    #[serde(default = "um")]
    pub certa: f64,
    #[serde(default)]
    pub errada: f64,
    #[serde(default)]
    pub branco: f64,
}
impl Default for Pontuacao {
    fn default() -> Self {
        Pontuacao { certa: 1.0, errada: 0.0, branco: 0.0 }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Bloco {
    pub id: String,
    #[serde(default)]
    pub nome: String,
    #[serde(default)]
    pub disciplinas: Vec<String>,
    pub minimo: Option<f64>,
    pub fracao: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Eliminatoria {
    /// "zero" | "minimo_total" | "minimo_disciplina"
    pub tipo: String,
    #[serde(default)]
    pub disciplinas: Vec<String>,
    pub disciplina: Option<String>,
    pub minimo: Option<f64>,
    pub fracao: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Classificacao {
    pub corte: Option<f64>,
    pub corte_sd: Option<f64>,
    pub imediatas: Option<f64>,
    pub imediatas_sd: Option<f64>,
    pub primeiro: Option<f64>,
    pub primeiro_sd: Option<f64>,
    pub fonte: Option<String>,
    /// Portão de habilitação antes da classificação final, medido numa parte da prova
    /// (ex.: Transpetro 2026, item 7.1.2 d: só os primeiros pela nota dos Específicos têm a
    /// nota total apurada). Quem fica abaixo dele não é classificado, mesmo com total alto.
    #[serde(default)]
    pub portao: Option<Portao>,
}

/// Corte de uma etapa intermediária de classificação, como fração dos pontos de um bloco.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Portao {
    /// Bloco da spec cuja nota decide o portão.
    pub bloco: String,
    #[serde(default)]
    pub nome: String,
    /// Fração dos pontos do bloco (estimativa) e seu desvio.
    pub corte: f64,
    pub corte_sd: Option<f64>,
    pub fonte: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Assunto {
    pub id: String,
    #[serde(default)]
    pub nome: String,
    /// Questões previstas pelo plano do edital (pode ser fracionário em specs estimadas).
    #[serde(default)]
    pub questoes: f64,
    /// Média do que a banca cobrou nas provas reais.
    #[serde(default)]
    pub historico: f64,
    pub incidencia: Option<String>,
    pub edital: Option<String>,
    /// Nós da taxonomia canônica que este assunto cobre (opcional).
    #[serde(default)]
    pub taxon: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Disciplina {
    pub id: String,
    #[serde(default)]
    pub nome: String,
    pub bloco: Option<String>,
    #[serde(default)]
    pub questoes: f64,
    pub peso: Option<f64>,
    pub formato: Option<Formato>,
    #[serde(default)]
    pub assuntos: Vec<Assunto>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Redacao {
    #[serde(default)]
    pub pontos: f64,
    #[serde(default)]
    pub minimo: f64,
    #[serde(default)]
    pub classifica: bool,
    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Spec {
    pub id: String,
    #[serde(default)]
    pub nome: String,
    #[serde(default)]
    pub curto: String,
    #[serde(default)]
    pub banca: String,
    #[serde(default)]
    pub cargo: String,
    #[serde(default)]
    pub edital: String,
    /// AAAA-MM-DD ou null.
    pub data_prova: Option<String>,
    pub duracao_min: Option<f64>,
    #[serde(default)]
    pub formato: Formato,
    #[serde(default)]
    pub pontuacao: Pontuacao,
    /// "ponto" (ponto para todos) ou "desconsiderar".
    pub anuladas: Option<String>,
    #[serde(default)]
    pub blocos: Vec<Bloco>,
    #[serde(default)]
    pub eliminatorias: Vec<Eliminatoria>,
    #[serde(default)]
    pub classificacao: Classificacao,
    #[serde(default)]
    pub peso_historico: f64,
    /// Quantas provas da banca sustentam a incidência (`historico`): é o tamanho da amostra da
    /// Dirichlet que sorteia a composição de cada prova simulada (D-047). Sem o campo,
    /// `HISTORICO_PROVAS_PADRAO`. Banca pouco conhecida → número pequeno → previsão mais larga.
    #[serde(default)]
    pub historico_provas: Option<f64>,
    #[serde(default)]
    pub disciplinas: Vec<Disciplina>,
    pub redacao: Option<Redacao>,
    #[serde(default)]
    pub ajuste_dificuldade: f64,
    /// Campos que o motor não usa, preservados (aviso, fontes, etc.).
    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
}

/// Chance de acertar sem saber.
pub fn chance_acaso(tipo: &str, k: u32) -> f64 {
    match tipo {
        "ce" => 0.5,
        "disc" | "red" => 0.0,
        _ => 1.0 / (k.max(2) as f64),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DiscInfo {
    pub id: String,
    pub nome: String,
    pub c: f64,
    pub tipo: String,
    pub peso: f64,
    pub n: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AssInfo {
    pub id: String,
    pub nome: String,
    pub disc: usize,
    pub c: f64,
}

/// Provas da banca supostas atrás da incidência quando a spec não diz (D-047).
pub const HISTORICO_PROVAS_PADRAO: f64 = 3.0;

/// Uma disciplina da prova como distribuição de assuntos.
#[derive(Debug, Clone, Serialize)]
pub struct CompDisc {
    pub d: usize,
    pub n: u32,
    pub c: f64,
    pub w: f64,
    pub assuntos: Vec<(String, f64)>,
    /// Concentração da Dirichlet da composição: provas observadas × questões da disciplina
    /// (o "tamanho da amostra" de onde saiu a incidência).
    pub kappa: f64,
}

/// Onde o modelo de conhecimento guarda a habilidade de um assunto da spec:
/// um nó (taxonomia canônica ou chave local) e a disciplina-mãe desse nó.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Chave {
    pub disc: String,
    pub no: String,
    pub peso: f64,
}

/// Questão esperada de cada assunto na prova.
#[derive(Debug, Clone, Serialize)]
pub struct Vaga {
    pub a: String,
    pub d: usize,
    pub c: f64,
    pub w: f64,
    pub esperadas: f64,
}

/// Spec indexada + mapa para o modelo de conhecimento + dificuldade média do banco.
#[derive(Debug, Clone)]
pub struct Concurso {
    pub spec: Spec,
    pub disc: Vec<DiscInfo>,
    pub ass: HashMap<String, AssInfo>,
    pub comp: Vec<CompDisc>,
    /// assunto da spec -> nós do modelo de conhecimento (com peso).
    pub mapa: HashMap<String, Vec<Chave>>,
    /// assunto da spec -> (média, desvio) da dificuldade b dos itens do banco.
    pub banco: HashMap<String, (f64, f64)>,
}

impl Concurso {
    pub fn novo(spec: Spec) -> Self {
        let fmt_geral = spec.formato.clone();
        let mut disc = Vec::new();
        let mut ass = HashMap::new();
        for (i, d) in spec.disciplinas.iter().enumerate() {
            let f = d.formato.clone().unwrap_or_else(|| fmt_geral.clone());
            let c = chance_acaso(&f.tipo, f.alternativas);
            disc.push(DiscInfo {
                id: d.id.clone(),
                nome: d.nome.clone(),
                c,
                tipo: f.tipo.clone(),
                peso: d.peso.unwrap_or(1.0),
                n: d.questoes,
            });
            for a in &d.assuntos {
                ass.insert(a.id.clone(), AssInfo { id: a.id.clone(), nome: a.nome.clone(), disc: i, c });
            }
        }
        let comp = composicao(&spec, &disc);
        Concurso { spec, disc, ass, comp, mapa: HashMap::new(), banco: HashMap::new() }
    }

    pub fn id(&self) -> &str {
        &self.spec.id
    }

    /// Chave padrão de um assunto quando não há taxonomia: local ao concurso.
    pub fn chave_local(&self, assunto: &str) -> Chave {
        let d = self.ass.get(assunto).map(|a| self.disc[a.disc].id.as_str()).unwrap_or("?");
        Chave { disc: format!("{}/{}", self.spec.id, d), no: format!("{}/{}", self.spec.id, assunto), peso: 1.0 }
    }

    /// Nós do modelo que representam um assunto (mapa ou chave local).
    pub fn chaves(&self, assunto: &str) -> Vec<Chave> {
        match self.mapa.get(assunto) {
            Some(v) if !v.is_empty() => v.clone(),
            _ => vec![self.chave_local(assunto)],
        }
    }

    /// Questões esperadas de cada assunto na prova (peso para prioridade e θ equivalente).
    pub fn vagas(&self) -> Vec<Vaga> {
        let mut out = Vec::new();
        for x in &self.comp {
            for (a, p) in &x.assuntos {
                out.push(Vaga { a: a.clone(), d: x.d, c: x.c, w: x.w * x.n as f64 * p, esperadas: x.n as f64 * p });
            }
        }
        out
    }

    /// Dificuldade média (e desvio) dos itens do banco num assunto.
    pub fn banco_de(&self, assunto: &str) -> (f64, f64) {
        self.banco.get(assunto).copied().unwrap_or((0.0, 0.8))
    }

    pub fn nome_assunto(&self, assunto: &str) -> String {
        self.ass.get(assunto).map(|a| a.nome.clone()).unwrap_or_else(|| assunto.to_string())
    }
}

/// Onde caem os pontos de uma prova, por nó do modelo de conhecimento (D-056): cada assunto
/// leva o seu peso esperado na nota (questões esperadas × peso da disciplina), repartido entre os
/// nós que o representam. Soma 1. Chave = (disciplina-mãe, nó), a mesma do modelo.
pub fn pontos_por_no(cc: &Concurso) -> HashMap<(String, String), f64> {
    let mut out: HashMap<(String, String), f64> = HashMap::new();
    for v in cc.vagas() {
        let ks = cc.chaves(&v.a);
        let tot: f64 = ks.iter().map(|k| k.peso.max(0.0)).sum::<f64>();
        for k in &ks {
            let f = if tot > 0.0 { k.peso.max(0.0) / tot } else { 1.0 / ks.len() as f64 };
            *out.entry((k.disc.clone(), k.no.clone())).or_default() += v.w * f;
        }
    }
    let soma: f64 = out.values().sum();
    if soma > 0.0 {
        for x in out.values_mut() {
            *x /= soma;
        }
    }
    out
}

/// Quanto de duas provas cai nos MESMOS nós (D-056): Σ min(pontos de A no nó, pontos de B no nó).
/// 1 = a mesma prova; 0 = nada em comum pelo nó (o que se aprende numa ainda ajuda a outra pela
/// disciplina e pelo nível geral, então isto é um piso do que se transfere). Simétrica.
pub fn sobreposicao(a: &Concurso, b: &Concurso) -> f64 {
    let pa = pontos_por_no(a);
    let pb = pontos_por_no(b);
    pa.iter().map(|(k, x)| x.min(*pb.get(k).unwrap_or(&0.0))).sum::<f64>().clamp(0.0, 1.0)
}

/// Por disciplina de `b`: que fração dos pontos dela cai em nós que a prova `a` também cobra.
/// Mesma ordem de `b.disc`.
pub fn cobertura_por_disciplina(a: &Concurso, b: &Concurso) -> Vec<f64> {
    let nos_a: std::collections::HashSet<String> = pontos_por_no(a).into_keys().map(|(_, no)| no).collect();
    let mut tot = vec![0.0; b.disc.len()];
    let mut dentro = vec![0.0; b.disc.len()];
    for v in b.vagas() {
        let ks = b.chaves(&v.a);
        let soma: f64 = ks.iter().map(|k| k.peso.max(0.0)).sum::<f64>();
        for k in &ks {
            let f = if soma > 0.0 { k.peso.max(0.0) / soma } else { 1.0 / ks.len() as f64 };
            tot[v.d] += v.w * f;
            if nos_a.contains(&k.no) {
                dentro[v.d] += v.w * f;
            }
        }
    }
    tot.iter().zip(&dentro).map(|(t, d)| if *t > 0.0 { d / t } else { 0.0 }).collect()
}

/// Cada disciplina tem N questões fixas; o assunto de cada uma é incerto: mistura o
/// plano do edital (`questoes`) com o que a banca cobrou (`historico`), com peso
/// `peso_historico`, mais uma suavização pequena (assunto que nunca caiu pode cair).
fn composicao(spec: &Spec, disc: &[DiscInfo]) -> Vec<CompDisc> {
    let lam = spec.peso_historico;
    let provas = spec.historico_provas.unwrap_or(HISTORICO_PROVAS_PADRAO).max(1.0);
    let mut out = Vec::new();
    for (i, d) in spec.disciplinas.iter().enumerate() {
        let n = d.questoes.round().max(0.0) as u32;
        if n == 0 || d.assuntos.is_empty() {
            continue;
        }
        let soma_q: f64 = d.assuntos.iter().map(|a| a.questoes).sum::<f64>().max(1e-9);
        let soma_h: f64 = d.assuntos.iter().map(|a| a.historico).sum();
        let eps = 0.15 / d.assuntos.len() as f64;
        let bruto: Vec<f64> = d
            .assuntos
            .iter()
            .map(|a| {
                let q = a.questoes / soma_q;
                let h = if soma_h > 0.0 { a.historico / soma_h } else { q };
                (1.0 - lam) * q + lam * h + eps
            })
            .collect();
        let tot: f64 = bruto.iter().sum();
        out.push(CompDisc {
            d: i,
            n,
            c: disc[i].c,
            w: disc[i].peso,
            assuntos: d.assuntos.iter().zip(bruto).map(|(a, b)| (a.id.clone(), b / tot)).collect(),
            kappa: provas * n as f64,
        });
    }
    out
}

#[cfg(test)]
mod testes_sobreposicao {
    use super::*;

    fn cc(id: &str, assuntos: &[(&str, f64, &str)]) -> Concurso {
        let ass: Vec<String> = assuntos.iter().map(|(a, q, _)| format!(r#"{{"id":"{a}","questoes":{q}}}"#)).collect();
        let total: f64 = assuntos.iter().map(|(_, q, _)| q).sum();
        let s: Spec = serde_json::from_str(&format!(
            r#"{{"id":"{id}","peso_historico":0,"disciplinas":[{{"id":"d","questoes":{total},"assuntos":[{}]}}],"classificacao":{{"corte":0.6,"primeiro":0.9}}}}"#,
            ass.join(",")
        ))
        .unwrap();
        let mut c = Concurso::novo(s);
        for (a, _, no) in assuntos {
            if !no.is_empty() {
                c.mapa.insert(a.to_string(), vec![Chave { disc: "lp".into(), no: no.to_string(), peso: 1.0 }]);
            }
        }
        c
    }

    #[test]
    fn sobreposicao_conta_os_mesmos_nos() {
        let a = cc("a", &[("x", 10.0, "lp.crase"), ("y", 10.0, "lp.regencia")]);
        let b = cc("b", &[("x", 10.0, "lp.crase"), ("z", 10.0, "")]);
        // metade de cada prova cai no mesmo nó (a suavização da composição mexe pouco)
        let s = sobreposicao(&a, &b);
        assert!((s - 0.5).abs() < 0.03, "{s}");
        assert!((sobreposicao(&b, &a) - s).abs() < 1e-12, "simétrica");
        assert!((sobreposicao(&a, &a) - 1.0).abs() < 1e-9);
        // nó local (sem taxonomia) nunca coincide com outro concurso
        let c = cc("c", &[("w", 10.0, "")]);
        assert!(sobreposicao(&b, &c) < 1e-12);
        let cob = cobertura_por_disciplina(&a, &b);
        assert!((cob[0] - 0.5).abs() < 0.03, "{cob:?}");
    }
}
