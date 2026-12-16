//! Native cursor images stay in window pixels, independent of HUD and world scale.
use super::*;
use winit::window::{CustomCursor, MAX_CURSOR_SIZE};

fn canvas(width: u32, height: u32) -> Result<SpriteFrame, &'static str> {
    if width.max(height) > u32::from(MAX_CURSOR_SIZE) {
        return Err("cursor including its hotspot exceeds the native size limit");
    }
    Ok(sprite([width, height], [0; 4]))
}

fn overlay_at(dst: &mut SpriteFrame, src: &SpriteFrame, x: u32, y: u32) {
    for (row, pixels) in src.pixels.chunks_exact(src.width as usize).enumerate() {
        let start = (y as usize + row) * dst.width as usize + x as usize;
        for (out, pixel) in dst.pixels[start..].iter_mut().zip(pixels) {
            if pixel[3] != 0 {
                *out = *pixel;
            }
        }
    }
}

// TIG allows a signed hotspot outside the bitmap. Winit requires it to
// be inside, so extend the transparent border without moving the ink.
fn native_frame(frame: SpriteFrame) -> Result<SpriteFrame, &'static str> {
    let (x, y) = frame.hotspot;
    let left = x.min(0).unsigned_abs();
    let top = y.min(0).unsigned_abs();
    let width = frame.width.saturating_add(left).max(x.max(0) as u32 + 1);
    let height = frame.height.saturating_add(top).max(y.max(0) as u32 + 1);
    if (width, height) == (frame.width, frame.height) {
        return Ok(frame);
    }
    let mut padded = canvas(width, height)?;
    overlay_at(&mut padded, &frame, left, top);
    padded.hotspot = (x.max(0), y.max(0));
    Ok(padded)
}

// CE sub_573740 places the pointer over the inventory ART, then replaces
// the composite hotspot with the pointer's origin.
fn throw_frame(item: &SpriteFrame, arrow: &SpriteFrame) -> Result<SpriteFrame, &'static str> {
    let mut frame = canvas(
        item.width.max(arrow.width + 2),
        item.height.max(arrow.height + 2),
    )?;
    overlay_at(&mut frame, item, 0, 0);
    overlay_at(&mut frame, arrow, 2, 2);
    frame.hotspot = (2, 2);
    Ok(frame)
}

impl CursorClip {
    pub(super) fn new(path: &str, first: &LoadedFrame) -> Self {
        Self {
            path: path.into(),
            winner: first.source.to_string(),
            hotspots: vec![],
            period: Duration::from_millis(
                1000 / first.decoded.frames_per_second.clamp(1, 1000) as u64,
            ),
            sources: vec![],
            handles: vec![],
        }
    }

    pub(super) fn push(&mut self, frame: SpriteFrame) -> Result<(), Box<dyn Error>> {
        let frame = native_frame(frame)?;
        let (x, y) = (frame.hotspot.0.try_into()?, frame.hotspot.1.try_into()?);
        self.sources.push(CustomCursor::from_rgba(
            frame.pixels.into_flattened(),
            frame.width.try_into()?,
            frame.height.try_into()?,
            x,
            y,
        )?);
        self.hotspots.push([x, y]);
        Ok(())
    }

    pub(super) fn frame_at(&self, elapsed: Duration) -> usize {
        ((elapsed.as_millis() / self.period.as_millis()) % self.hotspots.len() as u128) as usize
    }
}

impl Hud {
    pub(in crate::viewer) fn prepare_cursor(
        &mut self,
        mode: CursorMode,
        reader: Option<&mut InventoryReader>,
    ) -> CursorMode {
        if self.cursors.contains_key(&mode) {
            return mode;
        }
        if let CursorMode::Throw(art) = mode
            && self.unavailable_throw_art != Some(art)
            && let Some(reader) = reader
            && let Some(arrow) = &self.cursor_arrow
        {
            match throw_clip(reader, art, arrow) {
                Ok(clip) => {
                    self.cursors
                        .retain(|key, _| !matches!(key, CursorMode::Throw(_)));
                    self.cursors.insert(mode, clip);
                    return mode;
                }
                Err(e) => {
                    self.unavailable_throw_art = Some(art);
                    eprintln!("Cannot load throw cursor {art:#x}: {e}");
                }
            }
        }
        if mode == CursorMode::Technology && self.cursors.contains_key(&CursorMode::Skill) {
            return CursorMode::Skill;
        }
        CursorMode::Default
    }
}

fn throw_clip(
    reader: &mut InventoryReader,
    art: u32,
    arrow: &SpriteFrame,
) -> Result<CursorClip, Box<dyn Error>> {
    let item = reader.inventory_art(art)?;
    let mut clip = CursorClip::new(&item.source.virtual_path, &item);
    clip.push(throw_frame(&item.decoded.frame, arrow)?)?;
    Ok(clip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_hotspots_keep_the_original_distance_to_the_pointer() {
        let mut icon = sprite([2, 1], [1; 4]);
        icon.hotspot = (-1, 0);
        let padded = native_frame(icon.clone()).unwrap();
        assert_eq!((padded.width, padded.hotspot), (3, (0, 0)));
        assert_eq!(padded.pixels, [[0; 4], [1; 4], [1; 4]]);
        icon.hotspot = (2, -2);
        let padded = native_frame(icon.clone()).unwrap();
        assert_eq!(
            (padded.width, padded.height, padded.hotspot),
            (3, 3, (2, 0))
        );
        assert_eq!(&padded.pixels[6..], &[[1; 4], [1; 4], [0; 4]]);
        icon.hotspot = (i32::MIN, i32::MAX);
        assert!(native_frame(icon).is_err());
    }

    #[test]
    fn throw_pointer_overlays_the_item_at_the_grab_point() {
        let item = sprite([4, 3], [1; 4]);
        let mut arrow = sprite([2, 2], [2; 4]);
        arrow.pixels[1] = [0; 4];
        let combined = throw_frame(&item, &arrow).unwrap();
        assert_eq!(
            (combined.width, combined.height, combined.hotspot),
            (4, 4, (2, 2))
        );
        assert_eq!(
            &combined.pixels[10..],
            &[[2; 4], [1; 4], [0; 4], [0; 4], [2; 4], [2; 4]]
        );
    }
}
