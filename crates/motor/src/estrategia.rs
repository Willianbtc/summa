//! 8. O QUE DEPENDE DO ATLETA DENTRO DAS REGRAS DO EDITAL (D-032).
//!
//! * **Redação** (BB, Caixa): a nota da redação é uma variável da prova, não um detalhe. Sem
//!   nenhuma redação corrigida o Summa usa um prior fraco e conservador; cada redação corrigida
//!   pela IA puxa a estimativa (Normal–Normal, com as recentes valendo mais).
//! * **Certo/errado e qualquer formato em que a errada desconta** (Cebraspe): responder ou deixar
//!   em branco é decisão. A regra ótima sai da calibração do próprio atleta: em cada nível de
//!   certeza (chute, dúvida, certeza), responder só compensa se o acerto observado passa do ponto
//!   de equilíbrio da banca (½ no certo/errado com errada = −1).
//! * **Meta conservadora**: a nota de corte é desconhecida até o resultado; a meta é a nota que
//!   fica acima do corte estimado com 90% de segurança.

use crate::num::{clamp, fi, DIA_MS};
use crate::spec::{Concurso, Pontuacao};
use serde::Serialize;

pub mod param {
    /// Redação sem nenhuma corrigida: prior fraco (fração da nota máxima). Abaixo do mínimo
    /// típico da Cesgranrio (70%): quem nunca escreveu para a banca não pode contar com a redação.
    pub const RED_PRIOR_MEDIA: f64 = 0.65;
    pub const RED_PRIOR_SD: f64 = 0.15;
    /// Variação entre redações da mesma pessoa somada à variação da correção.
    pub const RED_SD_OBS: f64 = 0.10;
    /// Variação do dia da prova (tema, cansaço) em torno do nível do atleta.
    pub const RED_SD_DIA: f64 = 0.07;
    /// Meia-vida (dias) do peso de uma redação antiga: quem treina melhora.
    pub const RED_MEIA_VIDA: f64 = 45.0;
    /// Prior de cada nível de certeza [chute, dúvida, certeza]: frequência e acerto.
    pub const CE_FREQ0: [f64; 3] = [0.15, 0.30, 0.55];
    pub const CE_ACERTO0: [f64; 3] = [0.50, 0.65, 0.90];
    /// Força do prior, em respostas-fantasma por nível (some depressa com dados reais).
    pub const CE_FORCA0: f64 = 4.0;
    /// Respostas para a calibração deixar de ser provisória.
    pub const CE_MEDIDA: u32 = 30;
    /// Meta conservadora: quantil de 90% do corte estimado.
    pub const META_Z: f64 = 1.2816;
}

pub const NOMES_CERTEZA: [&str; 3] = ["chute", "dúvida", "certeza"];

// ------------------------------------------------------------------ redação

/// Nível de redação do atleta (fração da nota máxima) com a incerteza.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct EstRedacao {
    pub media: f64,
    pub sd: f64,
    /// Redações corrigidas usadas.
    pub n: u32,
    /// false = só o prior (nenhuma redação corrigida).
    pub medida: bool,
}

/// `obs` = (instante ms, nota/máximo) de cada redação corrigida.
pub fn estimar_redacao(obs: &[(i64, f64)], agora: i64, prior: Option<(f64, f64)>) -> EstRedacao {
    let (m0, s0) = prior.unwrap_or((param::RED_PRIOR_MEDIA, param::RED_PRIOR_SD));
    let mut prec = 1.0 / (s0 * s0);
    let mut soma = m0 * prec;
    let s2 = param::RED_SD_OBS * param::RED_SD_OBS;
    for &(t, x) in obs {
        let dias = ((agora - t) as f64 / DIA_MS).max(0.0);
        let w = 0.5f64.powf(dias / param::RED_MEIA_VIDA);
        prec += w / s2;
        soma += w * clamp(x, 0.0, 1.0) / s2;
    }
    EstRedacao { media: soma / prec, sd: (1.0 / prec).sqrt(), n: obs.len() as u32, medida: !obs.is_empty() }
}

/// Prior da redação de um concurso: `prior_media`/`prior_sd` na spec (`redacao`), senão o padrão.
pub fn prior_redacao(cc: &Concurso) -> Option<(f64, f64)> {
    let r = cc.spec.redacao.as_ref()?;
    let m = r.extra.get("prior_media").and_then(|x| x.as_f64());
    let s = r.extra.get("prior_sd").and_then(|x| x.as_f64());
    Some((m.unwrap_or(param::RED_PRIOR_MEDIA), s.unwrap_or(param::RED_PRIOR_SD)))
}

// ------------------------------------------------------------------ certo/errado

#[derive(Debug, Clone, Serialize)]
pub struct NivelCe {
    pub nivel: &'static str,
    pub n: u32,
    pub acertos: u32,
    /// Acerto estimado (dados + prior fraco).
    pub acerto: f64,
    /// Chance de o acerto real passar do ponto de equilíbrio.
    pub p_compensa: f64,
    /// Fração das respostas neste nível.
    pub freq: f64,
    /// A regra: responder (true) ou deixar em branco (false).
    pub responder: bool,
}

/// Calibração da certeza num formato em que a errada desconta.
#[derive(Debug, Clone, Serialize)]
pub struct CalibCe {
    pub niveis: Vec<NivelCe>,
    pub n: u32,
    /// false = poucas respostas: a regra ainda vem quase toda do prior.
    pub medida: bool,
    /// Acerto mínimo para responder compensar (½ no certo/errado com errada = −1).
    pub equilibrio: f64,
    /// Pontos esperados a mais por 100 itens seguindo a regra, contra responder tudo.
    pub ganho_por_100: f64,
}

/// Acerto a partir do qual responder vale mais que deixar em branco.
pub fn equilibrio(p: &Pontuacao) -> f64 {
    let d = p.certa - p.errada;
    if d <= 0.0 {
        return 0.0;
    }
    clamp((p.branco - p.errada) / d, 0.0, 1.0)
}

/// `resps` = (acerto 0/1, certeza 0/1/2) das respostas inéditas no formato.
pub fn calibrar_ce(resps: &[(f64, u8)], p: &Pontuacao) -> CalibCe {
    let eq = equilibrio(p);
    let mut n = [0u32; 3];
    let mut a = [0u32; 3];
    for &(y, cz) in resps {
        let k = (cz as usize).min(2);
        n[k] += 1;
        a[k] += (y >= 0.5) as u32;
    }
    let tot: u32 = n.iter().sum();
    let f0 = param::CE_FORCA0;
    let mut niveis = Vec::new();
    let mut ganho = 0.0;
    for k in 0..3 {
        let nk = n[k] as f64;
        let acerto = (a[k] as f64 + f0 * param::CE_ACERTO0[k]) / (nk + f0);
        let sd = (acerto * (1.0 - acerto) / (nk + f0 + 1.0)).sqrt().max(1e-6);
        let freq = (nk + 3.0 * f0 * param::CE_FREQ0[k]) / (tot as f64 + 3.0 * f0);
        let valor = acerto * p.certa + (1.0 - acerto) * p.errada;
        let responder = valor > p.branco + 1e-12;
        if !responder {
            ganho += freq * (p.branco - valor);
        }
        niveis.push(NivelCe { nivel: NOMES_CERTEZA[k], n: n[k], acertos: a[k], acerto, p_compensa: fi((acerto - eq) / sd), freq, responder });
    }
    CalibCe { niveis, n: tot, medida: tot >= param::CE_MEDIDA, equilibrio: eq, ganho_por_100: 100.0 * ganho }
}

/// Para o Monte Carlo: P(nível | acertou) e P(nível | errou), e a regra por nível. Supõe que
/// o quanto a certeza separa acerto de erro (a "sensibilidade metacognitiva") não depende do
/// assunto: é a leitura padrão da teoria de detecção de sinal aplicada à confiança.
pub fn tabelas_ce(c: &CalibCe, p: &Pontuacao) -> ([f64; 3], [f64; 3], [bool; 3]) {
    let mut pc = [0.0; 3];
    let mut pw = [0.0; 3];
    let mut resp = [true; 3];
    for (k, nv) in c.niveis.iter().enumerate().take(3) {
        pc[k] = nv.freq * nv.acerto;
        pw[k] = nv.freq * (1.0 - nv.acerto);
        resp[k] = nv.acerto * p.certa + (1.0 - nv.acerto) * p.errada > p.branco + 1e-12;
    }
    let (sc, sw) = (pc.iter().sum::<f64>().max(1e-12), pw.iter().sum::<f64>().max(1e-12));
    for k in 0..3 {
        pc[k] /= sc;
        pw[k] /= sw;
    }
    (pc, pw, resp)
}

// ------------------------------------------------------------------ meta conservadora

#[derive(Debug, Clone, Serialize)]
pub struct Meta {
    /// Pontos para ficar dentro de vagas + cadastro com 90% de segurança.
    pub aprovacao: f64,
    /// Pontos para as vagas imediatas com 90% de segurança.
    pub imediatas: f64,
    /// Máximo da nota de classificação.
    pub max: f64,
    /// Portão intermediário (nome, pontos, máximo do bloco).
    pub portao: Option<MetaPortao>,
    /// Mínimo da redação, se houver.
    pub redacao_minimo: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MetaPortao {
    pub nome: String,
    pub bloco: String,
    pub pontos: f64,
    pub max: f64,
}

/// A meta não é o corte provável: é o corte provável mais a incerteza dele (quantil de 90%).
/// `max` = máximo da nota de classificação; `max_bloco` = máximo do bloco do portão.
pub fn meta(cc: &Concurso, max: f64, max_bloco: Option<f64>) -> Meta {
    let cl = &cc.spec.classificacao;
    let z = param::META_Z;
    let corte = cl.corte.unwrap_or(0.5) + z * cl.corte_sd.unwrap_or(0.05);
    let prim = cl.primeiro.unwrap_or(0.9);
    let imed0 = cl.imediatas.unwrap_or(cl.corte.unwrap_or(0.5) + 0.6 * (prim - cl.corte.unwrap_or(0.5)));
    let imed = imed0 + z * cl.imediatas_sd.or(cl.corte_sd).unwrap_or(0.05);
    let portao = cl.portao.as_ref().and_then(|p| {
        let mb = max_bloco?;
        Some(MetaPortao {
            nome: if p.nome.is_empty() { format!("Portão: {}", p.bloco) } else { p.nome.clone() },
            bloco: p.bloco.clone(),
            pontos: (clamp(p.corte + z * p.corte_sd.unwrap_or(0.05), 0.0, 1.0) * mb * 100.0).round() / 100.0,
            max: mb,
        })
    });
    let r = |x: f64| (clamp(x, 0.0, 1.0) * max * 100.0).round() / 100.0;
    Meta { aprovacao: r(corte), imediatas: r(imed.max(corte)), max, portao, redacao_minimo: cc.spec.redacao.as_ref().map(|x| x.minimo) }
}

/// RITMO DA PROVA (D-045). Orçamento de tempo por questão: a duração menos uma reserva para
/// passar as respostas para a folha (5% da prova, no máximo 10 minutos), dividida pelas
/// questões. Devolve (segundos por questão, minutos de reserva). Questão não alcançada vale
/// zero na prova real: o orçamento existe para nenhuma ficar para trás.
pub fn orcamento_de_tempo(duracao_min: f64, questoes: usize) -> Option<(f64, f64)> {
    if !(duracao_min > 0.0) || questoes == 0 {
        return None;
    }
    let reserva = (duracao_min * 0.05).min(10.0);
    Some(((duracao_min - reserva) * 60.0 / questoes as f64, reserva))
}

/// Respostas com tempo para o ritmo de uma disciplina dizer alguma coisa.
pub const RITMO_MIN_N: usize = 5;

/// Situação do ritmo numa disciplina, pela mediana do tempo por questão contra o orçamento:
/// "folga" (até 90%), "no-limite" (até 115%), "lento" (acima) ou "pouco" (poucas respostas).
pub fn situacao_ritmo(mediana_s: f64, orcamento_s: f64, n: usize) -> &'static str {
    if n < RITMO_MIN_N || !(orcamento_s > 0.0) {
        "pouco"
    } else if mediana_s <= 0.9 * orcamento_s {
        "folga"
    } else if mediana_s <= 1.15 * orcamento_s {
        "no-limite"
    } else {
        "lento"
    }
}

/// Mediana (a questão em que você se distraiu não puxa a conta como puxaria a média).
pub fn mediana(v: &mut [f64]) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    Some(if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn orcamento_e_ritmo_da_prova() {
        // Transpetro 2026: 4 h para 60 questões; reserva de 10 min para a folha
        let (s, r) = orcamento_de_tempo(240.0, 60).unwrap();
        assert!((r - 10.0).abs() < 1e-12 && (s - 230.0).abs() < 1e-9, "{s} {r}");
        // prova curta: reserva de 5%
        let (s, r) = orcamento_de_tempo(60.0, 30).unwrap();
        assert!((r - 3.0).abs() < 1e-12 && (s - 114.0).abs() < 1e-9);
        assert!(orcamento_de_tempo(0.0, 10).is_none() && orcamento_de_tempo(60.0, 0).is_none());
        assert_eq!(situacao_ritmo(180.0, 230.0, 10), "folga");
        assert_eq!(situacao_ritmo(240.0, 230.0, 10), "no-limite");
        assert_eq!(situacao_ritmo(300.0, 230.0, 10), "lento");
        assert_eq!(situacao_ritmo(300.0, 230.0, 2), "pouco");
        assert_eq!(mediana(&mut [5.0, 1.0, 900.0]), Some(5.0));
        assert_eq!(mediana(&mut [1.0, 3.0]), Some(2.0));
        assert_eq!(mediana(&mut []), None);
    }

    #[test]
    fn redacao_aprende_com_as_corrigidas() {
        let sem = estimar_redacao(&[], 0, None);
        assert!(!sem.medida && (sem.media - param::RED_PRIOR_MEDIA).abs() < 1e-12);
        let dia = DIA_MS as i64;
        let boas: Vec<(i64, f64)> = (0..4).map(|i| (i * dia, 0.84)).collect();
        let com = estimar_redacao(&boas, 4 * dia, None);
        assert!(com.media > 0.78 && com.sd < sem.sd, "{com:?}");
        // redação antiga pesa menos que a recente
        let velha_ruim = estimar_redacao(&[(0, 0.4), (200 * dia, 0.85)], 200 * dia, None);
        assert!(velha_ruim.media > 0.75, "{velha_ruim:?}");
    }

    #[test]
    fn regra_do_certo_errado_vem_da_calibracao() {
        let ce = Pontuacao { certa: 1.0, errada: -1.0, branco: 0.0 };
        assert!((equilibrio(&ce) - 0.5).abs() < 1e-12);
        // chute com 40% de acerto, dúvida 60%, certeza 92%
        let mut r = vec![];
        for i in 0..50 {
            r.push((if i < 20 { 1.0 } else { 0.0 }, 0u8));
            r.push((if i < 30 { 1.0 } else { 0.0 }, 1u8));
            r.push((if i < 46 { 1.0 } else { 0.0 }, 2u8));
        }
        let c = calibrar_ce(&r, &ce);
        assert!(c.medida);
        assert!(!c.niveis[0].responder && c.niveis[1].responder && c.niveis[2].responder);
        assert!(c.ganho_por_100 > 1.0, "deixar os chutes em branco rende: {}", c.ganho_por_100);
        // sem desconto (Cesgranrio), responder sempre compensa
        let me = Pontuacao { certa: 1.0, errada: 0.0, branco: 0.0 };
        assert!(calibrar_ce(&r, &me).niveis.iter().all(|n| n.responder));
        // tabelas condicionais somam 1
        let (pc, pw, _) = tabelas_ce(&c, &ce);
        assert!((pc.iter().sum::<f64>() - 1.0).abs() < 1e-9 && (pw.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert!(pw[0] > pc[0], "o chute aparece mais nos erros");
    }
}
