use super::*;
use crate::content::quest::Status;
use npc::tests::reply;

use super::arronax::ARRONAX;

#[test]
#[ignore = "requires installed data and both native assassination return saves"]
fn installed_kerghan_assignment_returns() {
    let temp = save::Store::temporary();
    for (name, complete) in [
        ("kherganafterkillingthebanished", true),
        ("talking with khergan after killing arronax", false),
    ] {
        let mut s = playtest_state(name);
        let (mut w, mut r) = tulla::restore(&s);
        let clock = Clock::from_save(s.clock);
        w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
        let xp = w.character_statistics().base[18];
        assert_eq!(
            w.script_state().quests.status(1031, false),
            Some(Status::Accepted)
        );
        assert!(w.script_state().global_flag(2666));
        assert!(w.script_state().global_flag(2043));
        assert_eq!(w.script_state().global_flag(2048), complete);
        let key = w.active_npc(ARRONAX).unwrap();
        let (npc, _) = w.cache.npc(key).unwrap();
        assert_eq!(npc.script_name(), Some(6436));
        assert!(
            w.cache
                .inventory
                .npc_vitals(
                    npc.id,
                    &npc.prototype.as_ref().unwrap().defaults,
                    &npc.instance()
                )
                .1
                .current_health
                <= 0
        );
        let key = w.active_npc(KERGHAN_ID).unwrap();
        pillar::approach(&mut w, &mut r, key);
        let dialog = Attachment {
            owner: KERGHAN_ID.into(),
            event: Event::Dialogue,
            script: 1105,
            initial: Default::default(),
        };
        assert_eq!(
            w.script_state()
                .read(&dialog, crate::content::script::Slot::GlobalVariable(1088)),
            Some(if complete { 3 } else { 0 })
        );
        let turn = &w.conversation().unwrap().turn;
        assert_eq!(turn.line, 395);
        assert_eq!(
            turn.responses.iter().any(|r| r.available && r.next == 414),
            complete
        );
        assert_eq!(
            turn.responses
                .iter()
                .any(|r| r.available && r.id == Some(399)),
            !complete
        );
        let status = if complete {
            Status::Completed
        } else {
            Status::Accepted
        };
        if complete {
            reply(&mut r, &mut w, 396);
            assert_eq!(w.conversation().unwrap().turn.line, 414);
            assert_eq!(w.script_state().quests.status(1031, false), Some(status));
            assert!(!w.script_state().ending_requested);
            reply(&mut r, &mut w, 415);
        } else {
            reply(&mut r, &mut w, 399);
            assert_eq!(w.script_state().speeches.len(), 1);
            assert_eq!(w.script_state().speeches[0].line, 410);
            assert!(r.present_script_speech(&mut w));
            assert_eq!(w.ability_message(), "Then do so and return.");
        }
        assert!(w.conversation().is_none());
        assert!(!r.choose_dialogue_response(&mut w, 0));
        assert!(!r.present_script_speech(&mut w));
        assert_eq!(w.script_state().quests.status(1031, false), Some(status));
        let rewarded_xp = xp + if complete { 13_800 } else { 0 };
        assert_eq!(w.character_statistics().base[18], rewarded_xp);
        assert!(!w.script_fade_pending());
        assert_eq!(w.script_state().ending_requested, complete);
        save_at(&w, &mut s, &temp, "After reporting to Kerghan");
        (w, r) = tulla::restore(&temp.load("auto").unwrap());
        assert_eq!(w.script_state().quests, s.scripts.quests);
        assert_eq!(w.character_statistics().base[18], rewarded_xp);
        assert!(w.conversation().is_none() && !r.present_script_speech(&mut w));
        if complete {
            assert_eq!(
                crate::content::script::ending_slides(r.resources(), w.script_state()).unwrap(),
                [1]
            );
        }
        assert_eq!(w.take_ending(), complete);
        assert!(!w.take_ending());
    }
    std::fs::remove_dir_all(temp.directory()).unwrap();
}
