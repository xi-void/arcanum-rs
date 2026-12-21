//! Matched, fixed-clock checks using the live sector worker and Vulkan compositor.
use super::*;
use arcanum_rs::gpu::{Compositor, hardware_adapter, instance, read_buffer};
use std::{fs::File, path::PathBuf};
use wgpu::{TextureFormat, TextureUsages};

#[test]
#[ignore = "installed M167 slots and Vulkan hardware"]
fn installed_m167_overview() {
    overview(false);
}

#[test]
#[ignore = "installed M167 Tarant slot and Vulkan hardware"]
fn installed_m167_resize_and_pan() {
    overview(true);
}

fn overview(resize: bool) {
    let adapter = hardware_adapter(&instance(), None).unwrap();
    let format = TextureFormat::Rgba8Unorm;
    let mut gpu = Compositor::new(&adapter, format, true).unwrap();
    let store = save::Store::user().unwrap();
    let slots = store.slots().unwrap();
    let directory = std::env::var_os("ARCANUM_M167_CAPTURES").map(PathBuf::from);
    let samples =
        std::env::var("ARCANUM_M167_FRAMES").map_or(0, |s| s.parse::<u32>().unwrap().clamp(1, 120));
    let mut reader = InventoryReader::new(resources());
    let maps = Catalog::load(reader.resources()).unwrap();
    let mut hud = Hud::load_user(&ThemeSource::hud(), reader.resources(), Some(175)).unwrap();
    let standard = [
        (
            "Tarant daytime",
            &[(1920, 1080), (1280, 720), (800, 600)][..],
        ),
        ("Tarant nighttime", &[(1920, 1080)][..]),
        ("Caladon", &[(1920, 1080)][..]),
        ("Shrouded Hills", &[(1920, 1080)][..]),
        ("Schuyler basement", &[(1920, 1080)][..]),
    ];
    let surfaces = [
        (1920, 1080),
        (1920, 1200),
        (2560, 1440),
        (3440, 1440),
        (3840, 2160),
        (1920, 1080),
    ];
    let resizing = [("Tarant daytime", &surfaces[..])];
    for &(name, sizes) in if resize { &resizing[..] } else { &standard[..] } {
        let label = format!("M167 - {name}");
        let slot = slots
            .iter()
            .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == label))
            .unwrap();
        let state = store.load(&slot.id).unwrap();
        let clock = Clock::from_save(state.clock);
        let mut vfs = resources();
        let map = maps.find(&state.map).unwrap();
        let region = map.files(&mut vfs).unwrap().bounds();
        let home = region.camera(state.tile).unwrap();
        let mut stream = WorldStream::new(vfs, map.directory.clone(), region, state.tile)
            .unwrap()
            .with_saved_player(
                DoorStates::from_save(&state.doors[&state.map]).unwrap(),
                &state.objects,
                &maps,
            )
            .unwrap()
            .with_lighting(clock.hour(Duration::ZERO))
            .unwrap();
        stream.set_arrival_facing(state.facing);
        let (wake, ready) = std::sync::mpsc::channel();
        let mut world = stream
            .into_interactive(
                move || {
                    let _ = wake.send(());
                },
                false,
            )
            .unwrap();
        world.restore_script_state(state.scripts);
        let location = name.to_lowercase().replace(' ', "-");
        for &size in sizes {
            let (width, height) = size;
            let primary = !resize && name.starts_with("Tarant") && width == 1920;
            let scale = match width {
                1920.. => 175,
                1280 => 125,
                _ => 100,
            };
            hud.set_scale(scale);
            let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Live overview regression"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = target.create_view(&Default::default());
            for requested in [
                Zoom::One,
                Zoom::ThreeQuarters,
                Zoom::Half,
                Zoom::Quarter,
                Zoom::Two,
                Zoom::Three,
            ] {
                if (resize && requested != Zoom::Quarter)
                    || (!primary && !matches!(requested, Zoom::One | Zoom::Quarter))
                {
                    continue;
                }
                let settings = Settings {
                    zoom: requested,
                    ..Settings::default()
                }
                .for_surface(size);
                let zoom = settings.zoom;
                if resize {
                    assert_eq!(
                        zoom,
                        if width > 2560 {
                            Zoom::Half
                        } else {
                            Zoom::Quarter
                        }
                    );
                    let active = world.stats().cache.active_sectors;
                    for invalid in [(0, 0), (u32::MAX, 1)] {
                        assert!(
                            !world
                                .prepare_view(&home, invalid, requested, (0, 0))
                                .unwrap()
                                .ready
                        );
                        assert_eq!(world.stats().cache.active_sectors, active);
                    }
                }
                let frames = if resize {
                    2
                } else if primary {
                    samples
                } else {
                    samples.min(3)
                };
                let mut camera = home.clone();
                let mut previous = world.stats();
                let z = zoom.factor();
                let compare = name == "Tarant daytime" && primary && z < 1.;
                for i in 0..=2 * frames + u32::from(compare) * (1 + frames) {
                    let nearest = i > 2 * frames;
                    let moving = i > frames && !nearest;
                    let mode = if nearest {
                        "nearest"
                    } else if moving {
                        "pan"
                    } else if i == 0 {
                        "first"
                    } else {
                        "still"
                    };
                    let capture = i == 0 || i == 2 * frames + 1;
                    if capture {
                        camera = home.clone();
                    }
                    let delta = if moving && resize {
                        if i == frames + 1 {
                            let middle = |n: u32| (n / 64) * 64 + 32;
                            arcanum_rs::isometric::project_world_tile(
                                (middle(state.tile.0), middle(state.tile.1)),
                                state.tile,
                            )
                            .unwrap()
                        } else {
                            (2560, 0)
                        }
                    } else if moving {
                        (32, 0)
                    } else {
                        (0, 0)
                    };
                    if moving {
                        camera.pan(delta, size);
                    }
                    let start = Instant::now();
                    let preparation = loop {
                        while world.receive() {}
                        let plan = world.prepare_view(&camera, size, requested, delta).unwrap();
                        assert_eq!(plan.zoom, zoom);
                        if plan.ready {
                            break plan;
                        }
                        assert_eq!(
                            world.stats().cache.active_sectors,
                            previous.cache.active_sectors
                        );
                        ready.recv_timeout(Duration::from_secs(90)).unwrap();
                    };
                    let ready_us = start.elapsed().as_micros();
                    world.start_placed_player().unwrap();
                    hud.set_game_time(clock.game_second(Duration::ZERO));
                    hud.refresh_player_hud(&world);
                    hud.refresh_party(&mut reader, &world);
                    hud.refresh_hotkeys(&mut reader, &world);
                    hud.refresh_spellbook(&mut reader, &world);
                    hud.layout(size);
                    assert_eq!(hud.scale(), scale);
                    gpu.filter_world(!nearest);
                    let stats = gpu
                        .prepare_with_overlay(
                            size,
                            preparation.zoom,
                            scene_draws(
                                &world,
                                &camera,
                                preparation.zoom.logical(size),
                                Duration::ZERO,
                                settings,
                            ),
                            hud.draws(false),
                        )
                        .unwrap();
                    let mut encoder = gpu.device.create_command_encoder(&Default::default());
                    gpu.encode(&mut encoder, &view, [0; 3]).unwrap();
                    let cpu = start.elapsed();
                    let submission = gpu.queue.submit([encoder.finish()]);
                    let device = gpu.complete(submission).unwrap();
                    let total = start.elapsed();
                    let current = world.stats();
                    let cache = current.cache;
                    if resize && moving && size == (1920, 1200) {
                        assert_eq!(cache.active_sectors, if i == frames + 1 { 25 } else { 36 });
                    }
                    assert!(
                        cache.cached_sectors <= arcanum_rs::content::world::MAX_RESIDENT_SECTORS
                    );
                    assert!(stats.draws > 0);
                    eprintln!(
                        "overview {}",
                        serde_json::json!({
                            "scene":location,"size":size,"zoom":z,"mode":mode,"frame":i,"center":camera.position(),
                            "us":total.as_micros(),"cpu":cpu.as_micros(),"gpu":device.map(|t|t.as_micros()),
                            "ready":ready_us,"order":preparation.ordering.as_micros(),"shade":preparation.shading.as_micros(),
                            "hold":(current.view_hold-previous.view_hold).as_micros(),"draws":stats.draws,
                            "calls":stats.draw_calls,"textures":stats.texture_count,"texture_bytes":stats.texture_bytes,
                            "uploads":stats.uploaded,"uploaded_bytes":stats.uploaded_bytes,
                            "retired":stats.retired,"texture_evictions":stats.evicted,
                            "commands":stats.commands.as_micros(),"upload_time":stats.uploads.as_micros(),
                            "simulation":cache.simulation_sectors,
                            "active":cache.active_sectors,"cached":cache.cached_sectors,"rasters":cache.raster_bytes,
                            "art":cache.art.pixel_bytes,"reads":cache.sector_reads-previous.cache.sector_reads,
                            "evictions":cache.sector_evictions-previous.cache.sector_evictions
                        })
                    );
                    previous = current;
                    if capture
                        && !resize
                        && let Some(dir) = &directory
                    {
                        assert_eq!(camera.position(), (0, 0));
                        let mut encoder = gpu.device.create_command_encoder(&Default::default());
                        let (buffer, stride) = super::super::gpu::copy_pixels(
                            &gpu.device,
                            &mut encoder,
                            &target,
                            size,
                        );
                        let pixels =
                            read_buffer(&gpu.device, &buffer, gpu.queue.submit([encoder.finish()]))
                                .unwrap();
                        let suffix = if nearest { "-nearest" } else { "" };
                        let path =
                            dir.join(format!("{location}-{width}x{height}-{z}x{suffix}.png"));
                        super::super::gpu::write_png(
                            File::create_new(path).unwrap(),
                            &pixels,
                            stride,
                            size,
                            format,
                        )
                        .unwrap();
                    }
                }
            }
        }
    }
}
