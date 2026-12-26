//! Checks that need the user's own Amiga files. Set `TOL_AMIGA` to the
//! disk image or the folder with the game files; without it these tests
//! skip themselves (CI has no game files).

use tol_amiga::bytekiller::decompress;
use tol_amiga::graphics::sprite_cell_count;
use tol_amiga::maps::{tile_attributes, world_tile_index, ATTR_SOLID, WORLD_PLAYABLE_HEIGHT};
use tol_amiga::source::AmigaSource;

fn source() -> Option<AmigaSource> {
    let Some(p) = std::env::var_os("TOL_AMIGA") else {
        eprintln!("skipped: TOL_AMIGA is not set");
        return None;
    };
    Some(AmigaSource::open(std::path::Path::new(&p)).expect("open TOL_AMIGA"))
}

fn alldata(src: &AmigaSource) -> Vec<u8> {
    decompress(src.read("ALLDATA.CRN").expect("ALLDATA.CRN")).expect("decompress")
}

#[test]
fn tile_attributes_mark_solid_tiles() {
    let Some(src) = source() else { return };
    let d = alldata(&src);
    let attr = tile_attributes(&d).unwrap();
    let solid = attr.iter().filter(|&&a| a & ATTR_SOLID != 0).count();
    assert!((20..200).contains(&solid), "{solid} solid tiles");
    assert_ne!(attr[0x7F] & ATTR_SOLID, 0, "filler tile is solid");
}

#[test]
fn world_has_open_ground_and_obstacles() {
    let Some(src) = source() else { return };
    let d = alldata(&src);
    let attr = tile_attributes(&d).unwrap();
    let (mut open, mut blocked) = (0usize, 0usize);
    for ty in (0..WORLD_PLAYABLE_HEIGHT).step_by(7) {
        for tx in (0..2048).step_by(7) {
            let t = world_tile_index(&d, tx, ty).unwrap();
            if attr[t as usize] & ATTR_SOLID == 0 {
                open += 1;
            } else {
                blocked += 1;
            }
        }
    }
    assert!(
        open > 10_000 && blocked > 10_000,
        "{open} open, {blocked} blocked"
    );
}

#[test]
fn player_sprites_have_20_cells() {
    let Some(src) = source() else { return };
    for n in 0..3 {
        let d = decompress(src.read(&format!("CHARACT{n}.ST")).unwrap()).unwrap();
        assert_eq!(sprite_cell_count(&d), 20);
    }
}

#[test]
fn building_placements_from_am_game() {
    let Some(src) = source() else { return };
    let prog = decompress(src.read("AM-GAME").expect("AM-GAME")).expect("decompress AM-GAME");
    let p = tol_amiga::program::Placements::from_program(&prog).unwrap();
    assert_eq!(p.list.len(), 44, "{:?}", p.list);
    assert!(p.list.iter().all(|q| q.piece < 13));
    // Pieces 0 and 7 have a key, most have none.
    assert!(p.lock_item.iter().filter(|l| l.is_none()).count() >= 10);
    assert!(p.entry_layer.iter().all(|&l| (1..=2).contains(&l)));
    // Every placement covers the filler pattern of the world map.
    let d = alldata(&src);
    let q = p.list[0];
    let t = world_tile_index(&d, q.x, q.y).unwrap();
    assert_eq!(t, world_tile_index(&d, q.x + 4, q.y + 4).unwrap());
}

#[test]
fn items_people_and_conversations_from_am_game() {
    use tol_amiga::objects::{item_icons, Objects, ITEM_ICON_COUNT, ITEM_TYPES};
    let Some(src) = source() else { return };
    let prog = decompress(src.read("AM-GAME").unwrap()).unwrap();
    let o = Objects::from_program(&prog).unwrap();
    assert_eq!(o.item_names.len(), ITEM_TYPES);
    // The eight dagger frames share one name, as do the eight axe frames.
    assert!(o.item_names[6..14].iter().all(|n| *n == o.item_names[6]));
    assert!(o.item_names[14..22].iter().all(|n| *n == o.item_names[14]));
    assert!(o.items.len() >= 30, "{} items", o.items.len());
    assert!(o.items.iter().any(|i| i.ty == 6 && i.owner == -1));
    assert!(o.npcs.len() >= 60, "{} people", o.npcs.len());
    // The seven innkeepers (kind 1), one per inn.
    let inns: Vec<usize> = o
        .npcs
        .iter()
        .filter(|n| n.kind == 1)
        .map(|n| n.slot)
        .collect();
    assert_eq!(inns.len(), 7, "{inns:?}");
    let talkers = o.talk.iter().flatten().count();
    assert!(talkers >= 40, "{talkers} conversation scripts");
    assert!(inns.iter().all(|&s| o.talk[s].is_some()));
    let offers = o
        .talk
        .iter()
        .flatten()
        .filter(|t| t.offer.is_some())
        .count();
    assert!(offers >= 2, "{offers} offers");
    assert!(o.talk.iter().flatten().any(|t| t.question.is_some()));
    assert_eq!(item_icons(&alldata(&src)).len(), ITEM_ICON_COUNT);
}

#[test]
fn dungeon_areas_from_am_game() {
    use tol_amiga::objects::{AreaKind, Objects};
    let Some(src) = source() else { return };
    let prog = decompress(src.read("AM-GAME").unwrap()).unwrap();
    let o = Objects::from_program(&prog).unwrap();
    // Areas 2 and 3 are the two dungeons on the outdoor map.
    assert_eq!(o.areas[2].kind, AreaKind::Outdoors);
    assert_eq!(o.areas[3].kind, AreaKind::Outdoors);
    assert_eq!(o.areas[9].kind, AreaKind::Special);
    assert!(matches!(o.areas[0].kind, AreaKind::Building { .. }));
}

#[test]
fn story_code_from_am_game() {
    use tol_amiga::story::{adf, Machine, Story};
    let Some(src) = source() else { return };
    let prog = decompress(src.read("AM-GAME").expect("AM-GAME")).expect("decompress");
    let s = Story::from_program(&prog).unwrap();
    assert_eq!(s.block_end - s.block, adf::BLOCK_END - adf::BLOCK);
    let pairs: Vec<(u8, u8)> = s.gifts.iter().map(|g| (g.0, g.1)).collect();
    assert_eq!(
        pairs,
        vec![(0x27, 8), (0x1D, 0), (0x20, 0x24), (0x22, 0x24)]
    );
    assert_eq!(s.guards, [0x21, 0x23, 0x26]);
    assert_eq!(s.guard_area, 7);
    assert_eq!((s.uses.len(), s.takes.len()), (2, 2));
    assert!(s.init.1 > s.init.0 && s.init.1 - s.init.0 < 0x40);
    let o = tol_amiga::objects::Objects::from_program(&prog).unwrap();
    let mut m = Machine::new(&prog, &alldata(&src), o.text_base, o.talk_table).unwrap();
    for t in s.capture_text {
        assert!(m.message(t).is_some_and(|t| t.len() > 10));
    }
    for hp in s.hit_points {
        assert!(m.r8(hp + 1) > 0, "hit point table");
    }
    // The set-up starts the quest at stage 0 and the scripts run.
    m.set_var16(adf::QUEST, 7);
    let out = m.run_init();
    assert!(out.error.is_none() && out.stopped, "{out:?}");
    assert_eq!(m.var16(adf::QUEST), 0);
    let out = m.run_action(0);
    assert!(out.error.is_none(), "{out:?}");
    assert_eq!(m.var16(adf::QUEST), 1, "action 0 accepts the quest");
    // Every gift handler, use and take hook runs to its end.
    for &(ty, to, h) in &s.gifts.clone() {
        let mut d = [0; 8];
        d[0] = ty as u32;
        d[1] = to as u32;
        let out = m.run(h, d, &[]);
        assert!(out.error.is_none(), "gift {ty:#x}: {out:?}");
        assert!(!out.messages.is_empty(), "gift {ty:#x} says something");
    }
    let v = s.victory;
    let take = s.takes[1].1;
    let out = m.run(take, [0; 8], &[]);
    assert!(out.error.is_none(), "{out:?}");
    assert_eq!(m.r16(v), 1, "taking the Medallion wins");
    for &(_, h) in &s.uses.clone() {
        let out = m.run(h, [0; 8], &[]);
        assert!(out.error.is_none(), "{out:?}");
    }
    let out = m.run(s.door, [0; 8], &[s.door_general]);
    assert!(out.error.is_none(), "{out:?}");
    let out = m.run(s.exit, [0; 8], &[]);
    assert!(out.error.is_none(), "{out:?}");
}

#[test]
fn tile_animation_and_frames_from_am_game() {
    use tol_amiga::program::CODE_START;
    let Some(src) = source() else { return };
    let prog = decompress(src.read("AM-GAME").expect("AM-GAME")).expect("decompress");
    let data = decompress(src.read("ALLDATA.CRN").expect("ALLDATA")).expect("decompress");
    let a = tol_amiga::maps::tile_animation(&prog[CODE_START..], &data).unwrap();
    assert_eq!(a.first, 0xA0);
    assert_eq!(a.frames.len(), 8);
    assert_eq!(a.frames[0].len(), 32);
    assert_eq!(a.sources.len(), 128);
    // The frames differ (the water and fire move).
    assert_ne!(a.frames[0], a.frames[1]);
    let o = tol_amiga::objects::Objects::from_program(&prog).unwrap();
    assert_eq!(o.kind_frames.len(), 32);
    assert_eq!(o.kind_frames[1], 5, "the innkeeper has five frames");
    // The ending pictures carry ST palettes: white is full white.
    let raw = src.read("AMER_END.DAT").expect("AMER_END.DAT");
    let (_, streams) = tol_amiga::bytekiller::split_streams(raw);
    let p = tol_amiga::graphics::decode_picture(&streams[0].data, 128).unwrap();
    assert!(p.palette.contains(&[255, 255, 255]));
}

#[test]
fn schedules_from_am_game() {
    use tol_amiga::schedules::{Op, Schedules};
    let Some(src) = source() else { return };
    let prog = decompress(src.read("AM-GAME").expect("AM-GAME")).expect("decompress");
    let s = Schedules::from_program(&prog).unwrap();
    assert_eq!(s.scripts.len(), 72);
    let with = s.scripts.iter().filter(|c| !c.is_empty()).count();
    assert!((18..=24).contains(&with), "{with} schedules");
    // Slot 8 only starts wandering at hour 7.
    assert_eq!(s.scripts[8].len(), 1);
    assert_eq!(s.scripts[8][0].hour, 7);
    assert_eq!(s.scripts[8][0].op, Op::State(4));
    assert!(s.points.len() > 40);
    assert!(!s.places.is_empty());
    for p in s.points.values() {
        assert!(
            (0..2048).contains(&p.x) && (0..2048).contains(&p.y),
            "{p:?}"
        );
    }
}

#[test]
fn lore_from_am_game() {
    use tol_amiga::lore::Lore;
    use tol_amiga::objects::Objects;
    let Some(src) = source() else { return };
    let prog = decompress(src.read("AM-GAME").expect("AM-GAME")).expect("decompress");
    let o = Objects::from_program(&prog).unwrap();
    let l = Lore::from_program(&prog, o.text_base, o.item_names.len()).unwrap();
    // A new game starts upstairs in the Eralan inn (building 0) at 6.
    let st = l.start.expect("new game start");
    assert_eq!(
        (st.floor, st.building, st.way_in, st.exit_count),
        (2, 0, 4, 2000)
    );
    assert_eq!(st.hour, 6);
    assert_eq!(st.centre(), (589, 559));
    assert_eq!(l.rumours.len(), 8);
    assert!(
        l.rumours.iter().all(|r| r.len() > 20 && r.ends_with('.')),
        "{:?}",
        l.rumours
    );
    assert!(l.regions.iter().filter(|&&r| r >= 0).count() >= 10);
    assert!(l.region_rumours.iter().filter(|&&m| m != 0).count() >= 10);
    assert!(l.news_question.ends_with('?'));
    assert_eq!(l.no_news.len(), 2);
    assert_eq!(l.beds.len(), 7);
    assert!(l
        .beds
        .iter()
        .all(|b| (0..2048).contains(&b.x) && (0..2048).contains(&b.y)));
    let described = l.descriptions.iter().filter(|d| d.len() > 10).count();
    assert!(described >= 25, "{described} descriptions");
    assert!(!l.tablet.0.is_empty() && l.tablet.1.len() > l.tablet.0.len());
    assert_eq!(
        l.day.iter().map(|d| d.0).collect::<Vec<_>>(),
        vec![3, 7, 13]
    );
    assert!(l.time_of_day(1).is_some());
    eprintln!("{:#?}", (&l.rumours, &l.day, &l.beds, &l.descriptions));
}

#[test]
fn sounds_from_g14a6() {
    use tol_amiga::sounds::Sounds;
    let Some(src) = source() else { return };
    let prog = decompress(src.read("AM-GAME").expect("AM-GAME")).expect("decompress");
    let s = Sounds::from_files(&prog, src.read("g14a6").expect("g14a6")).unwrap();
    assert_eq!(s.list.len(), 27);
    let audible: Vec<usize> = (0..27).filter(|&n| s.get(n).is_some()).collect();
    assert!(audible.len() >= 12, "{audible:?}");
    // Take, hit, swing and death are among them.
    for n in [0x1A, 0x13, 0x12, 1] {
        let snd = s.get(n).unwrap_or_else(|| panic!("sound {n}"));
        assert!(snd.data.len() > 200 && snd.volume == 64 && snd.frames > 0);
        assert!((500.0..12_000.0).contains(&snd.rate()), "{}", snd.rate());
    }
    // The stairs (12, 13) are silent on the Amiga.
    assert!(s.get(12).is_none() && s.get(13).is_none());
}

#[test]
fn music_from_m_tunes() {
    use tol_amiga::music::{songs, Player};
    let Some(src) = source() else { return };
    let dec = |n: &str| decompress(src.read(n).expect(n)).expect("decompress");
    let start = dec("AM-START");
    let (t1, t2, t3) = (dec("M_TUNE1"), dec("M_TUNE2"), dec("M_TUNE3"));
    let intro = songs(&start, &[&t1, &t2]).unwrap();
    // The title tune from M_TUNE1, then one song for each story page.
    let files: Vec<usize> = intro.iter().map(|s| s.0).collect();
    assert_eq!(files, [0, 1, 1, 1, 1, 1, 1, 1, 1]);
    let end = songs(&dec("AM-END"), &[&t3]).unwrap();
    assert_eq!(end.len(), 2);
    for (_, song) in intro.iter().chain(end.iter()) {
        let mut p = Player::new();
        let mut energy = 0.0;
        for _ in 0..50 * 8 {
            p.frame(song);
            let mut buf = vec![0.0f32; 882];
            p.paula.render(song, &mut buf, 44100.0, 0.25);
            energy += buf.iter().map(|x| x * x).sum::<f32>();
        }
        assert!(energy > 1.0, "{energy}");
    }
}

#[test]
fn menu_hand_pointer_from_alldata() {
    use tol_amiga::graphics::{menu_pointer, MENU_POINTER_STEP, MENU_POINTER_X0, MENU_POINTER_Y};
    let Some(src) = source() else { return };
    let data = alldata(&src);
    let p = menu_pointer(&data).expect("menu pointer");
    assert_eq!((p.w, p.h), (32, 32));
    let opaque = p.transparent.iter().filter(|&&t| !t).count();
    assert!(opaque > 200, "pointer has {opaque} pixels");
    // The hand sits low in its cell: the top rows are empty, so at
    // y 176 the fingertip lands on the icon bar and the wrist is cut
    // off by the bottom of the screen.
    let first = (0..p.h)
        .find(|&y| (0..p.w).any(|x| !p.transparent[y * p.w + x]))
        .unwrap();
    assert!(first >= 8, "first drawn row {first}");
    assert!(MENU_POINTER_Y + first < 200);
    // The fingertip is at the left edge of the cell.
    let tip_x = (0..p.w)
        .find(|&x| (0..p.h).any(|y| !p.transparent[y * p.w + x]))
        .unwrap();
    assert!(tip_x <= 2, "fingertip x {tip_x}");
    // All eight icons are reached, and the last one stays on screen.
    assert_eq!(MENU_POINTER_X0 + 7 * MENU_POINTER_STEP + 32, 314);
    // Skin tones and the dark outline are palette indices of the game.
    assert!(p
        .px
        .iter()
        .zip(&p.transparent)
        .filter(|(_, &t)| !t)
        .all(|(&c, _)| c < 16));
}
