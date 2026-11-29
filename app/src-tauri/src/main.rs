//! Summa para Windows. A janela mostra as telas de `app/ui/` e toda a lógica vive no
//! `summa-nucleo` (o mesmo usado pela linha de comando da IA).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::Value;
use std::sync::Mutex;
use summa_nucleo::api::{despachar, Estado};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

struct App(Mutex<Estado>);

/// Porta única das telas: `invoke("summa", {acao, args})`.
#[tauri::command]
fn summa(estado: State<App>, acao: String, args: Value) -> Result<Value, String> {
    let mut e = estado.0.lock().map_err(|_| "estado travado".to_string())?;
    despachar(&mut e, &acao, &args).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn escolher_pasta(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let p = app.dialog().file().set_title("Escolha a pasta do atleta").blocking_pick_folder();
    Ok(p.and_then(|x| x.into_path().ok()).map(|x| x.to_string_lossy().to_string()))
}

#[tauri::command]
async fn escolher_arquivo(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let p = app.dialog().file().add_filter("JSON", &["json"]).set_title("Importar arquivo").blocking_pick_file();
    Ok(p.and_then(|x| x.into_path().ok()).map(|x| x.to_string_lossy().to_string()))
}

#[tauri::command]
fn tela_cheia(janela: tauri::WebviewWindow, ativo: Option<bool>) -> Result<bool, String> {
    let atual = janela.is_fullscreen().map_err(|e| e.to_string())?;
    let novo = ativo.unwrap_or(!atual);
    janela.set_fullscreen(novo).map_err(|e| e.to_string())?;
    Ok(novo)
}

#[tauri::command]
fn abrir_no_explorer(caminho: String) -> Result<(), String> {
    std::process::Command::new("explorer").arg(caminho).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            app.manage(App(Mutex::new(Estado::iniciar())));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![summa, escolher_pasta, escolher_arquivo, tela_cheia, abrir_no_explorer])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Summa");
}
