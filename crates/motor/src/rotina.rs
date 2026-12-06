//! A ROTINA do atleta em números (D-054): tempo de estudo sem contar nada duas vezes,
//! trechos contínuos, episódios do dia e o que funciona para ele.
//!
//! Tudo aqui é matemática pura sobre instantes em milissegundos; as datas no fuso local, a
//! leitura do banco e os textos ficam no núcleo (`nucleo/src/estatisticas.rs`).
//!
//! ## Tempo de estudo = união de intervalos
//! O mesmo minuto pode estar num bloco de foco E numa questão respondida dentro dele. Somar os
//! dois contaria o minuto duas vezes. Por isso o tempo de estudo é a UNIÃO dos intervalos
//! (blocos de foco menos as pausas declaradas, mais o tempo de cada questão), medida uma vez.
//!
//! ## O que funciona para você = resíduo do modelo
//! "Acerto mais de manhã" não quer dizer nada se de manhã as questões eram mais fáceis, ou se
//! as manhãs foram todas no mês em que você já sabia mais. O que se compara é o RESÍDUO de cada
//! resposta inédita, `r = y − p̂`: o acerto menos a chance que o modelo dava ANTES de você
//! responder (ela já leva em conta a dificuldade da questão e o quanto você sabia naquele dia).
//! Resíduo médio positivo num grupo = ali você rende acima do que o modelo espera.
//!
//! A diferença entre um grupo e o resto é encolhida para zero (prior normal com desvio
//! `TAU_EFEITO`, 5 p.p.: diferenças de hora do dia, cansaço etc. raramente passam disso). Com
//! poucas respostas o número fica perto de zero e o intervalo de 90% é largo: o programa só diz
//! "melhor" ou "pior" quando o intervalo inteiro está de um lado do zero.

/// Intervalo [início, fim) em milissegundos.
pub type Iv = (i64, i64);

/// Desvio do prior do efeito (5 pontos percentuais de acerto).
pub const TAU_EFEITO: f64 = 0.05;
/// Abaixo disto (respostas no grupo ou no resto), não há comparação.
pub const MIN_EFEITO: usize = 30;
/// z de 90% bicaudal.
const Z90: f64 = 1.6449;

/// Une intervalos que se sobrepõem ou que ficam a até `ponte` ms um do outro. Devolve em ordem.
pub fn unir_com_ponte(v: &[Iv], ponte: i64) -> Vec<Iv> {
    let mut a: Vec<Iv> = v.iter().copied().filter(|&(i, f)| f > i).collect();
    a.sort_unstable();
    let mut out: Vec<Iv> = Vec::with_capacity(a.len());
    for (i, f) in a {
        match out.last_mut() {
            Some(u) if i <= u.1 + ponte => u.1 = u.1.max(f),
            _ => out.push((i, f)),
        }
    }
    out
}

/// Une intervalos que se sobrepõem (ou se tocam).
pub fn unir(v: &[Iv]) -> Vec<Iv> {
    unir_com_ponte(v, 0)
}

/// Soma das durações (os intervalos já devem estar unidos).
pub fn total(v: &[Iv]) -> i64 {
    v.iter().map(|&(i, f)| (f - i).max(0)).sum()
}

/// Parte de cada intervalo que cai na janela [ini, fim).
pub fn cortar(v: &[Iv], ini: i64, fim: i64) -> Vec<Iv> {
    v.iter().filter_map(|&(i, f)| {
        let (a, b) = (i.max(ini), f.min(fim));
        (b > a).then_some((a, b))
    }).collect()
}

/// `a` menos `b` (os dois unidos e em ordem).
pub fn subtrair(a: &[Iv], b: &[Iv]) -> Vec<Iv> {
    let mut out = Vec::new();
    for &(mut i, f) in a {
        for &(bi, bf) in b {
            if bf <= i || bi >= f {
                continue;
            }
            if bi > i {
                out.push((i, bi));
            }
            i = i.max(bf);
            if i >= f {
                break;
            }
        }
        if i < f {
            out.push((i, f));
        }
    }
    out
}

/// O intervalo que contém `t`, se houver (busca binária; `v` unido e em ordem).
pub fn contendo(v: &[Iv], t: i64) -> Option<Iv> {
    let k = v.partition_point(|&(i, _)| i <= t);
    (k > 0 && t < v[k - 1].1).then(|| v[k - 1])
}

/// Mediana (None se vazio).
pub fn mediana(v: &[f64]) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    let mut a = v.to_vec();
    a.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    let n = a.len();
    Some(if n % 2 == 1 { a[n / 2] } else { (a[n / 2 - 1] + a[n / 2]) / 2.0 })
}

/// Efeito de um grupo de respostas contra o resto, em proporção de acerto (0,03 = 3 p.p.).
#[derive(Debug, Clone, PartialEq)]
pub struct Efeito {
    pub n: usize,
    pub n_resto: usize,
    /// Diferença crua dos resíduos médios (grupo − resto).
    pub bruto: f64,
    /// Diferença encolhida para zero (a que se mostra).
    pub efeito: f64,
    /// Intervalo de 90% (a posteriori).
    pub baixo: f64,
    pub alto: f64,
    /// "melhor" | "pior" | "igual" (intervalo cruza o zero).
    pub veredito: &'static str,
}

/// Compara os resíduos do grupo com os do resto. Cada resposta é `(y, p)`: acerto (0 a 1) e a
/// chance que o modelo dava antes. Variância de cada resíduo = p(1 − p) (Bernoulli com a chance
/// do modelo). None com menos de `MIN_EFEITO` respostas de um dos lados.
pub fn efeito(grupo: &[(f64, f64)], resto: &[(f64, f64)]) -> Option<Efeito> {
    if grupo.len() < MIN_EFEITO || resto.len() < MIN_EFEITO {
        return None;
    }
    let media_var = |v: &[(f64, f64)]| {
        let n = v.len() as f64;
        let m = v.iter().map(|&(y, p)| y - p).sum::<f64>() / n;
        let var = v.iter().map(|&(_, p)| (p * (1.0 - p)).max(0.01)).sum::<f64>() / (n * n);
        (m, var)
    };
    let (mg, vg) = media_var(grupo);
    let (mr, vr) = media_var(resto);
    let bruto = mg - mr;
    let s2 = vg + vr;
    let t2 = TAU_EFEITO * TAU_EFEITO;
    let k = t2 / (t2 + s2);
    let efeito = bruto * k;
    let sd = (t2 * s2 / (t2 + s2)).sqrt();
    let (baixo, alto) = (efeito - Z90 * sd, efeito + Z90 * sd);
    let veredito = if baixo > 0.0 { "melhor" } else if alto < 0.0 { "pior" } else { "igual" };
    Some(Efeito { n: grupo.len(), n_resto: resto.len(), bruto, efeito, baixo, alto, veredito })
}

/// Correlação de Pearson com intervalo de 90% pela transformação z de Fisher. None com menos
/// de 6 pares ou variância zero.
pub fn correlacao(xs: &[f64], ys: &[f64]) -> Option<(f64, f64, f64)> {
    let n = xs.len().min(ys.len());
    if n < 6 {
        return None;
    }
    let (mx, my) = (xs[..n].iter().sum::<f64>() / n as f64, ys[..n].iter().sum::<f64>() / n as f64);
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for k in 0..n {
        let (dx, dy) = (xs[k] - mx, ys[k] - my);
        sxy += dx * dy;
        sxx += dx * dx;
        syy += dy * dy;
    }
    if sxx <= 0.0 || syy <= 0.0 {
        return None;
    }
    let r = (sxy / (sxx * syy).sqrt()).clamp(-0.999_999, 0.999_999);
    let z = r.atanh();
    let se = 1.0 / ((n as f64) - 3.0).sqrt();
    Some((r, (z - Z90 * se).tanh(), (z + Z90 * se).tanh()))
}

/// Tamanho da árvore do bosque pelos minutos de foco do bloco (1 = muda … 5 = árvore adulta).
pub fn tamanho_arvore(min: f64) -> u8 {
    match min {
        m if m < 10.0 => 1,
        m if m < 25.0 => 2,
        m if m < 50.0 => 3,
        m if m < 90.0 => 4,
        _ => 5,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn uniao_nao_conta_o_mesmo_minuto_duas_vezes() {
        let m = 60_000;
        // bloco de 0 a 25 min; questões de 10 a 12 e de 24 a 27 min
        let u = unir(&[(0, 25 * m), (10 * m, 12 * m), (24 * m, 27 * m)]);
        assert_eq!(u, vec![(0, 27 * m)]);
        assert_eq!(total(&u), 27 * m);
        // ponte de 3 min junta questões próximas
        let q = unir_com_ponte(&[(0, m), (3 * m, 4 * m), (10 * m, 11 * m)], 3 * m);
        assert_eq!(q, vec![(0, 4 * m), (10 * m, 11 * m)]);
    }

    #[test]
    fn subtrair_tira_as_pausas() {
        let m = 60_000;
        let foco = vec![(0, 30 * m)];
        let pausas = vec![(5 * m, 8 * m), (20 * m, 22 * m)];
        let s = subtrair(&foco, &pausas);
        assert_eq!(s, vec![(0, 5 * m), (8 * m, 20 * m), (22 * m, 30 * m)]);
        assert_eq!(total(&s), 25 * m);
        assert_eq!(contendo(&s, 9 * m), Some((8 * m, 20 * m)));
        assert_eq!(contendo(&s, 21 * m), None);
        assert_eq!(cortar(&s, 4 * m, 10 * m), vec![(4 * m, 5 * m), (8 * m, 10 * m)]);
    }

    #[test]
    fn efeito_encolhe_com_pouco_dado_e_aparece_com_muito() {
        // grupo acerta 10 p.p. acima do esperado; resto exatamente o esperado
        let gera = |n: usize, acima: f64| -> Vec<(f64, f64)> {
            (0..n).map(|k| {
                let p = 0.6;
                // fração determinística de acertos = p + acima
                let y = if (k as f64 + 0.5) / n as f64 <= p + acima { 1.0 } else { 0.0 };
                (y, p)
            }).collect()
        };
        assert!(efeito(&gera(10, 0.1), &gera(100, 0.0)).is_none(), "pouco dado: sem comparação");
        let e = efeito(&gera(40, 0.1), &gera(400, 0.0)).unwrap();
        assert!(e.efeito < e.bruto && e.efeito > 0.0, "{e:?}");
        assert_eq!(e.veredito, "igual", "40 respostas ainda não bastam: {e:?}");
        let e = efeito(&gera(1500, 0.1), &gera(1500, 0.0)).unwrap();
        assert_eq!(e.veredito, "melhor", "{e:?}");
        assert!((e.efeito - 0.1).abs() < 0.03, "{e:?}");
        let e = efeito(&gera(1500, -0.1), &gera(1500, 0.0)).unwrap();
        assert_eq!(e.veredito, "pior");
    }

    #[test]
    fn correlacao_com_intervalo() {
        let xs: Vec<f64> = (0..20).map(|k| k as f64).collect();
        let ys: Vec<f64> = xs.iter().map(|x| 2.0 * x + if (*x as i64) % 2 == 0 { 1.0 } else { -1.0 }).collect();
        let (r, b, a) = correlacao(&xs, &ys).unwrap();
        assert!(r > 0.95 && b > 0.8 && a <= 1.0);
        assert!(correlacao(&xs[..5], &ys[..5]).is_none());
    }

    #[test]
    fn arvores_e_mediana() {
        assert_eq!(tamanho_arvore(5.0), 1);
        assert_eq!(tamanho_arvore(25.0), 3);
        assert_eq!(tamanho_arvore(120.0), 5);
        assert_eq!(mediana(&[3.0, 1.0, 2.0]), Some(2.0));
    }
}
