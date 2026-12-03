use super::*;
use arcanum_rs::content::world::{CombatCaption, CombatLabel};

#[derive(Deserialize)]
pub(super) struct Style {
    font: String,
    messages: String,
}

pub(super) struct TextFloats {
    font: MenuFont,
    messages: arcanum_rs::mes::Mes,
    assets: BTreeMap<(CombatCaption, [u8; 3]), Arc<LoadedFrame>>,
}

impl TextFloats {
    pub(super) fn load(
        style: Style,
        source: &ThemeSource,
        game: &mut Vfs,
    ) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            font: MenuFont::load(game, source, &style.font, 0)?,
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
        let ink = self.font.render(
            &self.text(caption),
            [199, self.font.line_height()],
            [r, g, b, 255],
            false,
        );
        let mut frame = sprite([ink.width + 1, ink.height + 1], [0; 4]);
        let stride = frame.width as usize;
        // TIG_FONT_SHADOW offsets the black glyph one pixel down and right.
        for (i, pixel) in ink.pixels.iter().enumerate() {
            let at = i / ink.width as usize * stride + i % ink.width as usize;
            frame.pixels[at + stride + 1] = [0, 0, 0, pixel[3]];
        }
        for (i, pixel) in ink.pixels.iter().enumerate().filter(|(_, p)| p[3] != 0) {
            let at = i / ink.width as usize * stride + i % ink.width as usize;
            blend_glyph(&mut frame.pixels[at], [r, g, b, 255], pixel[3]);
        }
        frame.hotspot.0 = (frame.width / 2) as i32;
        generated_frame("combat-text", frame)
    }
}

type CaptionDraw = (Arc<LoadedFrame>, (i32, i32), u8);

impl Hud {
    pub(in crate::viewer) fn combat_font_height(&self) -> Option<u32> {
        Some(self.combat_text.as_ref()?.font.line_height() + 2)
    }

    pub(in crate::viewer) fn combat_captions(
        &mut self,
        labels: Vec<CombatLabel>,
    ) -> Vec<CaptionDraw> {
        let Some(floats) = &mut self.combat_text else {
            return Vec::new();
        };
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
        let first = hud.combat_captions(vec![line()]);
        let second = hud.combat_captions(vec![line()]);
        let (art, anchor, opacity) = &second[0];
        assert!(Arc::ptr_eq(&first[0].0, art));
        assert_eq!((*anchor, *opacity), ((40, 20), 192));
        let frame = &art.decoded.frame;
        assert_eq!(frame.hotspot, ((frame.width / 2) as i32, 0));
        assert!(frame.pixels.iter().any(|p| p[0] == 255 && p[3] > 0));
    }
}
