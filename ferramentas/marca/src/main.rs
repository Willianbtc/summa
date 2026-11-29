//! Gera todos os ícones e PNGs da marca a partir dos SVG em `marca/` (a fonte única).
//! Uso (na raiz do repositório): `cargo run --release -p summa-ferramenta-marca`

use anyhow::{Context, Result};
use resvg::{tiny_skia, usvg};
use std::fs;
use std::path::Path;

fn render(svg: &Path, largura: u32, fontes: &usvg::Options) -> Result<tiny_skia::Pixmap> {
    let txt = fs::read_to_string(svg).with_context(|| format!("lendo {}", svg.display()))?;
    let tree = usvg::Tree::from_str(&txt, fontes)?;
    let tam = tree.size();
    let esc = largura as f32 / tam.width();
    let altura = (tam.height() * esc).round() as u32;
    let mut pm = tiny_skia::Pixmap::new(largura, altura).context("pixmap")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(esc, esc), &mut pm.as_mut());
    Ok(pm)
}

fn rgba(pm: &tiny_skia::Pixmap) -> Vec<u8> {
    pm.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect()
}

fn main() -> Result<()> {
    let mut opt = usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let marca = Path::new("marca");
    let icones = Path::new("app/src-tauri/icons");
    let png = marca.join("png");
    fs::create_dir_all(icones)?;
    fs::create_dir_all(&png)?;
    let grande = marca.join("summa-icone.svg");
    let pequeno = marca.join("summa-icone-pequeno.svg");
    let escolher = |px: u32| if px <= 48 { &pequeno } else { &grande };

    for (nome, px) in [("32x32.png", 32), ("128x128.png", 128), ("128x128@2x.png", 256), ("icon.png", 512)] {
        render(escolher(px), px, &opt)?.save_png(icones.join(nome))?;
    }
    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    for px in [16u32, 20, 24, 32, 40, 48, 64, 128, 256] {
        let pm = render(escolher(px), px, &opt)?;
        let img = ico::IconImage::from_rgba_data(px, px, rgba(&pm));
        dir.add_entry(ico::IconDirEntry::encode(&img)?);
    }
    dir.write(fs::File::create(icones.join("icon.ico"))?)?;
    fs::copy(icones.join("icon.ico"), Path::new("app/ui/img/favicon.ico"))?;

    render(&grande, 1024, &opt)?.save_png(png.join("summa-icone-1024.png"))?;
    render(&marca.join("summa-simbolo.svg"), 640, &opt)?.save_png(png.join("summa-simbolo-640.png"))?;
    render(&marca.join("summa-logo-horizontal.svg"), 1600, &opt)?.save_png(png.join("summa-logo-horizontal-1600.png"))?;
    render(&marca.join("summa-logo-horizontal-claro.svg"), 1600, &opt)?.save_png(png.join("summa-logo-horizontal-claro-1600.png"))?;
    render(&marca.join("summa-logo-horizontal-transparente.svg"), 1600, &opt)?.save_png(png.join("summa-logo-horizontal-transparente-1600.png"))?;
    // foto de perfil (WhatsApp, redes): quadrada, símbolo dentro do círculo de recorte
    render(&marca.join("summa-perfil.svg"), 1080, &opt)?.save_png(png.join("summa-perfil-1080.png"))?;
    render(&marca.join("summa-perfil-com-nome.svg"), 1080, &opt)?.save_png(png.join("summa-perfil-com-nome-1080.png"))?;
    println!("ícones gerados em {} e {}", icones.display(), png.display());
    Ok(())
}
