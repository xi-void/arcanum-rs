use super::*;
use crate::content::quest::Status;
use praetor::{offered, replies, status};
use shrouded_hills::{arrive, checkpoint, restore, talk};

mod amulet;
mod auguste;

const RETURN: &str = "000000000000000018f258eaf358951b000e956b00000001";
const WRECK: Tile = (96365, 113340);
const CHEST: &str = "2:3ad118eb698ee54bb3359adbdaa7ce99";
const AMULET: &str = "2:f463081325e43e4da32fcec8e3148bfb";

fn export(w: &InteractiveWorld, s: &mut save::State, label: &str) {
    if std::env::var("ARCANUM_M174_EXPORT").as_deref() == Ok("1") {
        snapshot(w, s);
        s.camera_offset = None;
        s.discovered
            .extend(w.script_state().marked_areas.iter().copied());
        pit::write_playtest(s, &format!("M174 - {label}"), None);
    }
}

fn recover(w: &mut InteractiveWorld, r: &mut InventoryReader, expected: Status) {
    r.use_container(w, inventory::parse_id(CHEST).unwrap())
        .unwrap();
    let item = w.inspect_item_owner(r.resources(), AMULET).unwrap();
    assert_eq!(item["current"]["id"], CHEST);
    assert_eq!(item["item_statistics"]["name"], 2802);
    assert_eq!(item["item_statistics"]["carry_scripts"][0][0], 1029);
    assert!(!w.script_state().global_flag(2696));
    r.transfer(w, AMULET, CHEST, "player", None).unwrap();
    status(w, 1001, expected);
    assert!(!w.script_state().global_flag(2696));
    let (default, message) = r.examine_backpack_item(w, AMULET).unwrap();
    assert!(!default && message.is_some());
    assert!(w.script_state().global_flag(2696));
}

#[test]
#[ignore = "requires installed UAP and the isolated Return to Praetor save"]
fn installed_m174_princess_aria() {
    let mut s = checkpoint(RETURN);
    let (mut w, mut r) = restore(&s);
    status(&w, 1000, Status::Achieved);
    talk(&mut w, &mut r, 1000, &[304, 432, 112, 411, 421]);
    status(&w, 1000, Status::Completed);
    // Vary the main story prerequisite independently of the completed tax job.
    w.cache.scripts.story_state = 11;
    talk(&mut w, &mut r, 1000, &[306]);
    assert!(offered(&w, 411) && !offered(&w, 412));
    replies(&mut w, &mut r, &[411, 421]);
    status(&w, 1001, Status::Unknown);
    w.cache.scripts.story_state = 12;
    export(&w, &mut s, "Praetor offers Aria");
    talk(&mut w, &mut r, 1000, &[306]);
    assert!(!offered(&w, 411) && offered(&w, 412));
    replies(&mut w, &mut r, &[412, 122]);
    status(&w, 1001, Status::Mentioned);
    talk(&mut w, &mut r, 1000, &[309, 121, 124, 127, 131]);
    status(&w, 1001, Status::Accepted);
    assert!(w.script_state().marked_areas.contains(&4));
    talk(&mut w, &mut r, 1000, &[]);
    assert!(offered(&w, 310) && !offered(&w, 311));
    replies(&mut w, &mut r, &[310, 178]);
    (w, r) = arrive(&mut w, &mut s, 5024, (496, 87));
    // Auguste's Elizabeth Dane disclosure requires Persuasion 12.
    w.cache.inventory.character.set_base_stat(7, 15).unwrap();
    praetor::skill(&mut w, 11, 3);
    export(&w, &mut s, "Auguste in Caladon");
    talk(
        &mut w,
        &mut r,
        1005,
        &[2, 17, 93, 117, 173, 181, 200, 205, 210],
    );
    status(&w, 1001, Status::Accepted);
    (w, r) = arrive(&mut w, &mut s, 5000, WRECK);
    export(&w, &mut s, "Razors Pointe");
    recover(&mut w, &mut r, Status::Achieved);
    (w, r) = arrive(&mut w, &mut s, 5070, (203, 224));
    export(&w, &mut s, "Report to Praetor");
    let before = w.character_statistics().base;
    let gold = w.inventory_counters()[0];
    talk(&mut w, &mut r, 1000, &[311]);
    assert!(offered(&w, 193) && offered(&w, 194));
    replies(&mut w, &mut r, &[193, 198, 200]);
    status(&w, 1001, Status::Completed);
    let temp = save::Store::temporary();
    save_at(&w, &mut s, &temp, "Aria reported");
    (w, r) = restore(&temp.load("auto").unwrap());
    std::fs::remove_dir_all(temp.directory()).unwrap();
    assert!(w.script_state().global_flag(2696));
    talk(&mut w, &mut r, 1000, &[312, 190]);
    status(&w, 1001, Status::Completed);
    status(&w, 1002, Status::Unknown);
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    assert_eq!(w.character_statistics().base[19], before[19] + 200);
    assert_eq!(w.inventory_counters()[0], gold + 250);
    assert!(
        r.contents(&w, None)
            .unwrap()
            .entries
            .iter()
            .any(|i| i.id == AMULET)
    );
}

#[test]
#[ignore = "requires installed UAP and the isolated Return to Praetor save"]
fn installed_m174_early_amulet() {
    let mut s = checkpoint(RETURN);
    let (mut w, _) = restore(&s);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, WRECK);
    status(&w, 1001, Status::Unknown);
    w.cache.inventory.character.set_base_stat(4, 4).unwrap();
    assert_eq!(w.character_statistics().speech_intelligence, 4);
    recover(&mut w, &mut r, Status::Unknown);
    status(&w, 1001, Status::Unknown);
    r.transfer(&mut w, AMULET, "player", CHEST, None).unwrap();
    w.cache.inventory.character.set_base_stat(4, 5).unwrap();
    assert_eq!(w.character_statistics().speech_intelligence, 5);
    r.transfer(&mut w, AMULET, CHEST, "player", None).unwrap();
    status(&w, 1001, Status::Achieved);
}
