use super::*;
use arcanum_rs::content::world::{CombatCaption, CombatLabel};

#[derive(Deserialize)]
pub(super) struct Style {
    role: Option<String>,
    font: String,
    messages: String,
}

pub(super) struct TextFloats {
    outline: Option<Arc<Face>>,
    raster_scale: u32,
    font: MenuFont,
    messages: arcanum_rs::mes::Mes,
    assets: BTreeMap<(CombatCaption, [u8; 3]), Arc<LoadedFrame>>,
}

impl TextFloats {
    pub(super) fn load(
        style: Style,
        source: &ThemeSource,
        game: &mut Vfs,
        typography: &Typography,
    ) -> Result<Self, Box<dyn Error>> {
        let mut font = MenuFont::load(game, source, &style.font, 0)?;
        font.font.blend = FontBlend::PaletteTint;
        Ok(Self {
            outline: typography.face(style.role.as_deref()).cloned(),
            raster_scale: 100,
            font,
            messages: arcanum_rs::content::load_mes(game, &style.messages)?.mes,
            assets: BTreeMap::new(),
        })
    }

    fn text(&self, caption: CombatCaption) -> String {
        let msg = |id| self.messages.get(id).unwrap_or_default();
        match caption {
            CombatCaption::Damage { health, fatigue } => {
                let mut text = format!("{health} {}", msg(1));
                if fatigue > 0 {
                    text.push_str(&format!(" {fatigue} {}", msg(10)));
                }
                text
            }
            CombatCaption::Poison(n) => format!("{} {n:+}", msg(0)),
            CombatCaption::Message(id) => msg(id).into(),
        }
    }

    fn asset(&self, caption: CombatCaption, [r, g, b]: [u8; 3]) -> Arc<LoadedFrame> {
        if let Some(face) = &self.outline {
            let text = face.text(&self.text(caption), self.font.font.clone());
            let scale = self.raster_scale;
            let edge = ui_pixels(1, scale);
            let width = text
                .lines(200, false, 100)
                .next()
                .map_or(0, |line| line.width);
            let rect = Rect {
                x: 0,
                y: 0,
                w: ui_pixels(width.min(200), scale) + edge,
                h: ui_pixels(face.pitch, scale) + edge,
            };
            let mut frame = sprite([rect.w, rect.h], [0; 4]);
            frame.hotspot.0 = (rect.w / 2) as i32;
            draw_text_passes(
                &mut frame,
                &text,
                (Align::Left, false, Some([10, 10, 10, 255])),
                rect,
                rect,
                scale,
                [r, g, b, 255],
            );
            return generated_frame("combat-text", frame);
        }
        let frame = self.font.render_shadowed(
            &self.text(caption),
            [200, self.font.line_height() + 1],
            [r, g, b, 255],
            false,
            Some([10, 10, 10, 255]),
        );
        generated_frame("combat-text", frame)
    }
}

type CaptionDraw = (Arc<LoadedFrame>, (i32, i32), u8);

impl Hud {
    pub(in crate::viewer) fn combat_font_height(&self) -> Option<u32> {
        let floats = self.combat_text.as_ref()?;
        Some(
            floats
                .outline
                .as_ref()
                .map_or_else(|| floats.font.line_height(), |face| face.pitch)
                + 2,
        )
    }

    pub(in crate::viewer) fn scalable_captions(&self) -> bool {
        self.combat_text
            .as_ref()
            .is_some_and(|floats| floats.outline.is_some())
    }

    pub(in crate::viewer) fn combat_captions(
        &mut self,
        labels: Vec<CombatLabel>,
        zoom: crate::viewer::Zoom,
    ) -> Vec<CaptionDraw> {
        let Some(floats) = &mut self.combat_text else {
            return Vec::new();
        };
        let scale = if floats.outline.is_some() {
            (zoom.factor().max(1.) * 100.) as u32
        } else {
            100
        };
        if floats.raster_scale != scale {
            floats.assets.clear();
            floats.raster_scale = scale;
        }
        // Keep GPU textures resident while lines move, then release them.
        let mut current = BTreeMap::new();
        let draws = labels
            .into_iter()
            .map(|label| {
                let key = (label.caption, label.color);
                let asset = current.entry(key).or_insert_with(|| {
                    floats
                        .assets
                        .remove(&key)
                        .unwrap_or_else(|| floats.asset(key.0, key.1))
                });
                (Arc::clone(asset), label.anchor, label.opacity)
            })
            .collect();
        floats.assets = current;
        draws
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires installed interface font 229 and combat.mes"]
    fn installed_combat_captions_use_vanilla_units_and_centered_native_art() {
        let root = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut game = Vfs::from_game(root, arcanum_rs::vfs::Policy::Ce).unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/classic/theme.toml");
        let mut hud = Hud::load(&ThemeSource::external(path), &mut game, Some(150)).unwrap();
        let caption = CombatCaption::Damage {
            health: 54,
            fatigue: 0,
        };
        let floats = hud.combat_text.as_ref().unwrap();
        assert_eq!(floats.text(caption), "54 HT");
        assert_eq!(
            floats.text(CombatCaption::Damage {
                health: 0,
                fatigue: 7
            }),
            "0 HT 7 FT"
        );
        let line = || CombatLabel {
            caption,
            color: [255; 3],
            opacity: 192,
            anchor: (40, 20),
        };
        let first = hud.combat_captions(vec![line()], crate::viewer::Zoom::One);
        let second = hud.combat_captions(vec![line()], crate::viewer::Zoom::Two);
        let (art, anchor, opacity) = &second[0];
        assert!(Arc::ptr_eq(&first[0].0, art));
        assert_eq!((*anchor, *opacity), ((40, 20), 192));
        let frame = &art.decoded.frame;
        assert_eq!(frame.hotspot, ((frame.width / 2) as i32, 0));
        assert!(frame.pixels.iter().any(|p| p[0] == 255 && p[3] > 0));
    }
}
