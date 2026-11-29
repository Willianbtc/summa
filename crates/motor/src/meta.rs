//! 7. METACOGNIÇÃO, RITMO E CURVA DE CANSAÇO.

use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Default)]
pub struct NivelCerteza {
    pub n: u32,
    pub acertos: u32,
    pub taxa: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Metacognicao {
    /// chute, dúvida, certeza
    pub por: [NivelCerteza; 3],
    /// Acerto quando diz "certeza" (deveria passar de 90–95%).
    pub confiabilidade_certeza: Option<f64>,
    /// > 0 = confiança demais; < 0 = insegurança (certeza declarada menos acerto real).
    pub excesso_confianca: Option<f64>,
    pub erros_com_certeza: u32,
    /// Discriminação: diferença de acerto entre "certeza" e "chute" (quanto maior, melhor
    /// a pessoa sabe o que sabe).
    pub resolucao: Option<f64>,
}

/// `(y, cz)` de cada resposta com certeza declarada.
pub fn metacognicao(resps: &[(f64, u8)]) -> Metacognicao {
    let mut por: [NivelCerteza; 3] = Default::default();
    let mut ecc = 0;
    for &(y, cz) in resps {
        let k = (cz as usize).min(2);
        por[k].n += 1;
        if y >= 0.5 {
            por[k].acertos += 1;
        } else if k == 2 {
            ecc += 1;
        }
    }
    for p in por.iter_mut() {
        p.taxa = if p.n > 0 { p.acertos as f64 / p.n as f64 } else { 0.0 };
    }
    // probabilidade subjetiva típica de cada nível
    let alvo = [0.35, 0.65, 0.95];
    let tot: u32 = por.iter().map(|p| p.n).sum();
    let excesso = if tot >= 10 {
        Some(por.iter().zip(alvo).map(|(p, a)| p.n as f64 * (a - p.taxa)).sum::<f64>() / tot as f64)
    } else {
        None
    };
    Metacognicao {
        confiabilidade_certeza: if por[2].n >= 5 { Some(por[2].taxa) } else { None },
        excesso_confianca: excesso,
        erros_com_certeza: ecc,
        resolucao: if por[2].n >= 5 && por[0].n >= 5 { Some(por[2].taxa - por[0].taxa) } else { None },
        por,
    }
}

/// Ponto de uma prova para a curva de cansaço: `p` é o acerto ESPERADO pelo modelo para o item
/// (assim, bloco difícil não é confundido com cansaço).
#[derive(Debug, Clone)]
pub struct PontoProva {
    pub tentativa: String,
    pub ordem: i64,
    pub ms: u32,
    pub y: f64,
    pub p: f64,
    pub d: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FaixaTempo {
    pub de: f64,
    pub ate: f64,
    pub n: u32,
    pub obs: f64,
    pub esp: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RendimentoDisc {
    pub d: String,
    pub n: u32,
    pub acerto: f64,
    pub por_min: f64,
    pub min_por_q: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Cansaco {
    pub n: usize,
    pub tentativas: usize,
    pub faixas: Vec<FaixaTempo>,
    /// Pontos percentuais por hora de prova (resíduo observado − esperado).
    pub inclinacao: Option<f64>,
    pub ep: Option<f64>,
    pub queda: bool,
    pub disc: Vec<RendimentoDisc>,
}

/// Resíduo (acertou − esperado) em função do tempo ATIVO acumulado de prova; regressão linear.
pub fn curva_cansaco(pontos: &[PontoProva], faixa_min: f64) -> Cansaco {
    let max_q = 20.0 * 60_000.0;
    let mut por: HashMap<&str, Vec<&PontoProva>> = HashMap::new();
    for p in pontos {
        por.entry(p.tentativa.as_str()).or_default().push(p);
    }
    let mut pts: Vec<(f64, f64, f64, &str, f64)> = Vec::new();
    let mut tentativas = 0;
    for (_, mut l) in por {
        if l.len() < 10 {
            continue;
        }
        tentativas += 1;
        l.sort_by_key(|p| p.ordem);
        let mut acc = 0.0;
        for p in l {
            let ms = (p.ms as f64).min(max_q);
            acc += ms;
            pts.push((acc / 60_000.0, p.y, p.p, p.d.as_str(), ms));
        }
    }
    let n = pts.len();
    let mut faixas: Vec<Option<FaixaTempo>> = Vec::new();
    for &(min, y, p, _, _) in &pts {
        let k = ((min / faixa_min).ceil() as usize).saturating_sub(1);
        if faixas.len() <= k {
            faixas.resize(k + 1, None);
        }
        let f = faixas[k].get_or_insert(FaixaTempo { de: k as f64 * faixa_min, ate: (k + 1) as f64 * faixa_min, n: 0, obs: 0.0, esp: 0.0 });
        f.n += 1;
        f.obs += y;
        f.esp += p;
    }
    let faixas: Vec<FaixaTempo> = faixas
        .into_iter()
        .flatten()
        .map(|f| FaixaTempo { obs: f.obs / f.n as f64, esp: f.esp / f.n as f64, ..f })
        .collect();
    let (mut inclinacao, mut ep) = (None, None);
    if n >= 40 {
        let nf = n as f64;
        let mx = pts.iter().map(|x| x.0).sum::<f64>() / nf;
        let r: Vec<f64> = pts.iter().map(|x| x.1 - x.2).collect();
        let mr = r.iter().sum::<f64>() / nf;
        let (mut sxx, mut sxy) = (0.0, 0.0);
        for (i, x) in pts.iter().enumerate() {
            sxx += (x.0 - mx).powi(2);
            sxy += (x.0 - mx) * (r[i] - mr);
        }
        if sxx > 0.0 {
            let b = sxy / sxx;
            let res: f64 = pts.iter().enumerate().map(|(i, x)| (r[i] - mr - b * (x.0 - mx)).powi(2)).sum::<f64>() / (nf - 2.0).max(1.0);
            inclinacao = Some(b * 60.0 * 100.0);
            ep = Some((res / sxx).sqrt() * 60.0 * 100.0);
        }
    }
    let mut pd: HashMap<&str, (u32, f64, f64)> = HashMap::new();
    for &(_, y, _, d, ms) in &pts {
        let e = pd.entry(d).or_default();
        e.0 += 1;
        e.1 += y;
        e.2 += ms;
    }
    let mut disc: Vec<RendimentoDisc> = pd
        .into_iter()
        .filter(|(_, v)| v.0 >= 5)
        .map(|(d, (k, y, ms))| RendimentoDisc {
            d: d.to_string(),
            n: k,
            acerto: y / k as f64,
            por_min: if ms > 0.0 { y / (ms / 60_000.0) } else { 0.0 },
            min_por_q: ms / k as f64 / 60_000.0,
        })
        .collect();
    disc.sort_by(|a, b| b.por_min.partial_cmp(&a.por_min).unwrap());
    let queda = matches!((inclinacao, ep), (Some(i), Some(e)) if i < -3.0 && i + 2.0 * e < 0.0);
    Cansaco { n, tentativas, faixas, inclinacao, ep, queda, disc }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn confianca_demais_aparece() {
        let mut r = vec![];
        for i in 0..20 {
            r.push((if i < 12 { 1.0 } else { 0.0 }, 2u8)); // diz certeza, acerta 60%
        }
        let m = metacognicao(&r);
        assert!(m.excesso_confianca.unwrap() > 0.2);
        assert_eq!(m.erros_com_certeza, 8);
    }

    #[test]
    fn detecta_queda_por_cansaco() {
        let mut pts = vec![];
        for t in 0..3 {
            for i in 0..60 {
                let y = if i < 30 { 1.0 } else if i % 3 == 0 { 1.0 } else { 0.0 };
                pts.push(PontoProva { tentativa: format!("t{t}"), ordem: i, ms: 240_000, y, p: 0.7, d: "lp".into() });
            }
        }
        let c = curva_cansaco(&pts, 30.0);
        assert!(c.queda, "inclinação {:?}", c.inclinacao);
    }
}
