//! Fondos privados, escenas y efectos declarativos de DEM Studio.
use crate::projects::{self, Store};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Scene {
    pub wallpaper: String,
    pub effect: String,
    pub dim: u8,
    pub intensity: u8,
    pub tint: String,
}
impl Default for Scene {
    fn default() -> Self {
        Self {
            wallpaper: "none".into(),
            effect: "none".into(),
            dim: 26,
            intensity: 65,
            tint: "#BCDEFF".into(),
        }
    }
}
impl Scene {
    pub fn validate(&self, root: &Path) -> Result<()> {
        let name = &self.wallpaper;
        if let Some(pair) = name.strip_prefix("blend:") {
            ensure!(
                pair.split_once(':')
                    .is_some_and(|(a, b)| crate::live::color(a) && crate::live::color(b)),
                "El degradado requiere dos colores"
            );
        } else if name.starts_with("photo:") {
            ensure!(
                photo_path(root, name)?.is_file(),
                "La foto ya no está disponible. Pide otra foto de tu galería."
            );
        } else {
            ensure!(matches!(name.as_str(),"none"|"cosmos"|"aurora"|"rainbow"|"eclipse"|"dunes"|"ocean"|"grid")||crate::live::color(name),"Fondo desconocido. Prueba cosmos, aurora, rainbow, eclipse, dunes, ocean, grid o un color #RRGGBB.");
        }
        ensure!(matches!(self.effect.as_str(),"none"|"stars"|"rain"|"snow"|"particles"|"matrix"|"meteors"|"network"),"Efecto desconocido. Usa stars, rain, snow, particles, matrix, meteors, network o none.");
        ensure!(
            self.dim <= 85 && self.intensity <= 100 && crate::live::color(&self.tint),
            "El oscurecimiento admite 0–85, intensidad 0–100 y tono #RRGGBB."
        );
        Ok(())
    }
}
fn photo_path(root: &Path, name: &str) -> Result<PathBuf> {
    let key = name
        .strip_prefix("photo:")
        .context("Falta la referencia a la foto")?;
    ensure!(
        key.len() == 64 && key.bytes().all(|c| c.is_ascii_hexdigit()),
        "Foto no válida"
    );
    Ok(root.join(format!(".studio-photo-{key}")))
}
pub fn load(store: &Store, name: &str) -> Result<String> {
    let s = String::from_utf8(projects::bytes(&photo_path(&store.root, name)?, 2_500_000)?)?;
    ensure!(
        format!("photo:{}", projects::hash(&s)) == name,
        "No se pudo verificar la foto"
    );
    Ok(s)
}
pub fn upload(store: &Store, jpeg: &str) -> Result<String> {
    let image = jpeg
        .strip_prefix("data:image/jpeg;base64,")
        .context("Usa la foto convertida por el panel Universo.")?;
    ensure!(
        jpeg.len() <= 2_500_000
            && image.starts_with("/9j/")
            && image.len() > 100
            && image.len().is_multiple_of(4)
            && image
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'=')),
        "Imagen demasiado grande o formato no permitido."
    );
    let name = format!("photo:{}", projects::hash(jpeg));
    let path = photo_path(&store.root, &name)?;
    if !path.try_exists()? {
        let count = fs::read_dir(&store.root)?
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with(".studio-photo-")
            })
            .count();
        ensure!(
            count < 40,
            "El historial de fondos está lleno. Guarda un fondo para liberar copias antiguas."
        );
        projects::atomic(&path, jpeg.as_bytes())?;
    }
    Ok(name)
}
// La primera foto puede estar esperando confirmación en otra pestaña.
pub fn prune<'a>(root: &Path, history: impl Iterator<Item = &'a Scene>) {
    let keep: Vec<_> = history
        .filter_map(|s| photo_path(root, &s.wallpaper).ok())
        .collect();
    let Ok(list) = fs::read_dir(root) else { return };
    let mut extra: Vec<_> = list
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with(".studio-photo-")
                && !keep.contains(&e.path())
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    extra.sort_unstable();
    for (_, p) in extra.into_iter().rev().skip(3) {
        let _ = fs::remove_file(p);
    }
}
pub fn decoration(t: &str, e: &str) -> bool {
    matches!(e, "glow" | "pulse" | "float" | "spin" | "glass" | "none")
        && (matches!(
            t,
            "brand"
                | "orb"
                | "field"
                | "title"
                | "kicker"
                | "startBuild"
                | "startFiles"
                | "startStudio"
                | "modelStatus"
                | "composer"
                | "prompt"
                | "send"
                | "plus"
                | "mode"
                | "header"
                | "nav"
                | "projectName"
                | "dock"
                | "shellForm"
                | "source"
                | "filename"
                | "saveFile"
                | "command"
                | "askFile"
                | "inspect"
                | "find"
                | "pin"
                | "newFile"
                | "reload"
                | "extensions"
        ) || t.starts_with("widget-")
            || t.starts_with("nav-")
            || t.starts_with("node:"))
        && (e != "spin" || matches!(t, "orb" | "brand" | "plus" | "send"))
}
pub fn hideable(t: &str) -> bool {
    matches!(
        t,
        "orb"
            | "field"
            | "title"
            | "kicker"
            | "starters"
            | "startFiles"
            | "startBuild"
            | "startStudio"
            | "modelStatus"
            | "shortcutBar"
            | "extensions"
            | "connection"
            | "chips"
            | "brand"
            | "memoryInfo"
    ) || t.starts_with("widget-")
}
