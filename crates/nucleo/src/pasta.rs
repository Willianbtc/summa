//! A PASTA DO ATLETA: tudo do estudante num lugar só, legível por humanos e pela IA.
//!
//! ```text
//! Summa/                      (padrão: %USERPROFILE%\Summa; escolhida no 1º uso)
//!   summa.db                  banco: usuários, questões, respostas, sessões
//!   CLAUDE.md                 manual para a IA do estudante (Claude Code)
//!   .claude/skills/           habilidades prontas da IA (gerar questões, corrigir, aula…)
//!   entrada/                  a IA (ou você) solta pacotes .json aqui; o Summa importa
//!   entrada/importados/       arquivos já importados
//!   entrada/com-erro/         arquivos recusados + o motivo
//!   saida/                    o Summa escreve aqui o desempenho para a IA ler
//!   concursos/                specs de concursos (o edital como dado)
//!   aulas/                    aulas, animações e simulações feitas pela IA
//!   editais/                  PDFs de editais e provas
//!   midia/                    imagens das questões
//!   backups/                  cópias automáticas do banco
//! ```

use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

/// Arquivos-modelo embutidos no programa (vêm de `modelos/pasta-do-atleta/`).
const MODELOS: &[(&str, &str)] = &[
    ("CLAUDE.md", include_str!("../../../modelos/pasta-do-atleta/CLAUDE.md")),
    ("LEIA-ME.md", include_str!("../../../modelos/pasta-do-atleta/LEIA-ME.md")),
    ("entrada/LEIA-ME.md", include_str!("../../../modelos/pasta-do-atleta/entrada/LEIA-ME.md")),
    (
        ".claude/skills/summa-gerar-questoes/SKILL.md",
        include_str!("../../../modelos/pasta-do-atleta/.claude/skills/summa-gerar-questoes/SKILL.md"),
    ),
    (
        ".claude/skills/summa-corrigir/SKILL.md",
        include_str!("../../../modelos/pasta-do-atleta/.claude/skills/summa-corrigir/SKILL.md"),
    ),
    (
        ".claude/skills/summa-treinador/SKILL.md",
        include_str!("../../../modelos/pasta-do-atleta/.claude/skills/summa-treinador/SKILL.md"),
    ),
    (
        ".claude/skills/summa-aula/SKILL.md",
        include_str!("../../../modelos/pasta-do-atleta/.claude/skills/summa-aula/SKILL.md"),
    ),
    (
        ".claude/skills/summa-novo-concurso/SKILL.md",
        include_str!("../../../modelos/pasta-do-atleta/.claude/skills/summa-novo-concurso/SKILL.md"),
    ),
    ("FORMATOS.md", include_str!("../../../docs/FORMATOS.md")),
];

const SUBPASTAS: &[&str] = &[
    "entrada",
    "entrada/importados",
    "entrada/com-erro",
    "saida",
    "concursos",
    "aulas",
    "editais",
    "midia",
    "backups",
];

/// Onde fica o arquivo que lembra qual é a pasta do atleta.
pub fn arquivo_config() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Summa").join("config.json")
}

/// Pasta padrão quando nada foi escolhido.
pub fn pasta_padrao() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Summa")
}

/// Pasta do atleta em uso: variável SUMMA_PASTA > config.json > None (primeiro uso).
pub fn pasta_configurada() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("SUMMA_PASTA") {
        return Some(PathBuf::from(p));
    }
    let txt = fs::read_to_string(arquivo_config()).ok()?;
    let v: serde_json::Value = serde_json::from_str(&txt).ok()?;
    v.get("pasta").and_then(|p| p.as_str()).map(PathBuf::from)
}

pub fn lembrar_pasta(p: &Path) -> Result<()> {
    let cfg = arquivo_config();
    if let Some(dir) = cfg.parent() {
        fs::create_dir_all(dir)?;
    }
    let v = serde_json::json!({ "pasta": p.to_string_lossy() });
    fs::write(&cfg, serde_json::to_string_pretty(&v)?)?;
    Ok(())
}

/// Cria (ou completa) a estrutura da pasta. Nunca sobrescreve um arquivo que o estudante
/// ou a IA já editou, exceto `FORMATOS.md` (referência gerada pelo programa).
pub fn preparar(p: &Path) -> Result<()> {
    fs::create_dir_all(p).with_context(|| format!("não consegui criar {}", p.display()))?;
    for s in SUBPASTAS {
        fs::create_dir_all(p.join(s))?;
    }
    for (rel, conteudo) in MODELOS {
        let destino = p.join(rel);
        if let Some(dir) = destino.parent() {
            fs::create_dir_all(dir)?;
        }
        if !destino.exists() || rel.ends_with("FORMATOS.md") {
            fs::write(&destino, conteudo)?;
        }
    }
    Ok(())
}

/// Copia o banco para `backups/` (no máximo um por dia; mantém os 14 mais recentes).
pub fn backup_diario(p: &Path) -> Result<Option<PathBuf>> {
    let db = p.join("summa.db");
    if !db.exists() {
        return Ok(None);
    }
    let dir = p.join("backups");
    fs::create_dir_all(&dir)?;
    let hoje = chrono::Local::now().format("%Y-%m-%d").to_string();
    let destino = dir.join(format!("summa-{hoje}.db"));
    if destino.exists() {
        return Ok(None);
    }
    // VACUUM INTO gera uma cópia consistente mesmo com o banco aberto.
    let c = rusqlite::Connection::open(&db)?;
    c.execute("VACUUM INTO ?1", [destino.to_string_lossy().to_string()])?;
    let mut todos: Vec<_> = fs::read_dir(&dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|x| x.file_name().map_or(false, |n| n.to_string_lossy().starts_with("summa-")))
        .collect();
    todos.sort();
    while todos.len() > 14 {
        let _ = fs::remove_file(todos.remove(0));
    }
    Ok(Some(destino))
}
