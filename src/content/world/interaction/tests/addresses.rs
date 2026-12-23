use super::*;
use crate::content::{
    map_atlas::{Atlas, TownNote},
    travel::Clock,
};

const SIGN: &str = "000000000000000018f385bf7afac7c90001f96c00000002";
const SIZE: (u32, u32) = (1280, 720);

#[test]
fn older_descriptions_only_fill_missing_module_rows() {
    let fixture = crate::content::tests::Fixture::new();
    fixture.write("mes/gamedesc.mes", b"{30000}{New name}\n{30001}{}");
    let mut vfs = Vfs::new(crate::vfs::Policy::Ordered);
    vfs.mount_directory(&fixture.0).unwrap();
    let mut reader = InventoryReader::new(vfs);
    reader.older_game_descriptions.push(
        crate::mes::Mes::parse(
            b"{12}{Wrong table}\n{30000}{Old name}\n{30001}{Hidden}\n{30002}{Address}",
        )
        .unwrap(),
    );
    assert_eq!(reader.description_text(30000, true), Some("New name"));
    assert_eq!(reader.description_text(30001, true), Some(""));
    assert_eq!(reader.description_text(30002, true), Some("Address"));
    assert_eq!(reader.description_text(30002, false), None);
    assert_eq!(reader.description_text(12, true), None);
}

#[test]
#[ignore = "requires installed Tarant scenery and the housesign save"]
fn installed_m173_residential_addresses() {
    let s = save::Store::user().unwrap().load(SIGN).unwrap();
    let (mut w, mut r) = tulla::restore(&s);
    let clock = Clock::from_save(s.clock);
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    let mut camera = w.region.camera(s.tile).unwrap();
    camera.follow(s.camera_offset.unwrap());
    for (tile, id, name, marked) in [
        (
            (61995, 65605),
            30345,
            "- 93 East End Avenue * The Zoological Society -",
            true,
        ),
        ((61998, 65598), 31047, "- East End Avenue -", false),
        ((61998, 65598), 31038, "- Vermillion Road -", false),
    ] {
        let index = w
            .cache
            .ordered
            .iter()
            .position(|row| {
                w.cache
                    .structure(row.key)
                    .is_some_and(|obj| obj.tile == tile && obj.fields.description == Some(id))
            })
            .expect(name);
        let key = w.cache.ordered[index].key;
        let draw = w
            .cache
            .visible_raster(
                index,
                Viewport::new(camera.position(), SIZE),
                Duration::ZERO,
            )
            .expect(name);
        let ((x, y), (width, height)) = scaled_sprite_rect(draw.sprite, draw.scale);
        let point = (0..height)
            .flat_map(|dy| (0..width).map(move |dx| ((x + dx) as u32, (y + dy) as u32)))
            .find(|&point| {
                w.update_hover(Some(point), SIZE, &camera, Duration::ZERO, Some(&mut r));
                w.cache.hover == Some(key)
            })
            .expect(name);
        let exam = r
            .examined_object(&mut w)
            .unwrap_or_else(|| panic!("missing {name} at {point:?}"));
        assert_eq!(exam.name, name);
        assert!(exam.hp.is_empty() && exam.lock.is_empty());
        if !marked {
            assert!(exam.townmark.is_none());
            continue;
        }
        let (town_id, object_tile) = exam.townmark.unwrap();
        assert_eq!(object_tile, tile);
        let mut atlas = Atlas::load(r.resources()).unwrap();
        let town = atlas.local(r.resources(), town_id).unwrap().unwrap();
        let radius = TownNote::hit_radius(r.resources()).unwrap();
        let player_town = w.player_map_position().unwrap().1;
        for expected in [true, false] {
            assert_eq!(
                atlas.mark_scenery(&town, player_town, town_id, tile, &exam.name, radius),
                expected
            );
        }
        assert_eq!(atlas.town_notes[&town_id][0].text, name);
    }
}
