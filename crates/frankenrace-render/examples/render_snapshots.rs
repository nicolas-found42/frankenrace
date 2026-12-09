//! Headless Vello GPU snapshot renderer for visual & Jev quality verification.
//! Run with: `cargo run -p frankenrace-render --example render_snapshots -- <out_dir>`

use std::path::PathBuf;

use frankenrace_render::{
    RenderResources, render_garage_preview, render_garage_thumb_strip, render_race_canvas,
};
use frankenrace_sim::{
    CameraView, CityFilter, InputState, LightMode, WeekendSim, car_catalog, track_catalog,
};
use imaging::record::Scene;
use imaging_vello::VelloRenderer;
use masonry::kurbo::Size;
use masonry::parley::{FontContext, LayoutContext};

fn render_scene_to_png(
    renderer: &mut VelloRenderer,
    scene: &Scene,
    width: u16,
    height: u16,
    path: &PathBuf,
) {
    let encoded = renderer
        .encode_scene(scene, u32::from(width), u32::from(height))
        .expect("encode Vello scene");
    let img = renderer
        .render(&encoded, width, height)
        .expect("render Vello scene");
    let rgba = image::RgbaImage::from_raw(img.width, img.height, img.data)
        .expect("valid RGBA image");
    rgba.save(path).expect("save PNG snapshot");
    println!("Saved {} ({}x{})", path.display(), img.width, img.height);
}

fn main() {
    let out_dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| ".afk/snapshots".to_string()),
    );
    std::fs::create_dir_all(&out_dir).expect("create snapshot dir");

    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        .expect("wgpu adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
        .expect("wgpu device");
    let mut renderer = VelloRenderer::new(device, queue).expect("VelloRenderer");

    let mut resources = RenderResources::new();
    let mut font_cx = FontContext::new();
    let mut layout_cx = LayoutContext::new();

    let mut sim = WeekendSim::new(true).expect("WeekendSim");
    sim.start_from_grid();
    for _ in 0..95 {
        sim.step(0.04, InputState::default(), 1024.0, 680.0);
    }

    let shots: &[(&str, CameraView, LightMode, [f64; 6], bool)] = &[
        ("follow_day.png", CameraView::Follow, LightMode::Day, [0.0; 6], false),
        ("pursuit_day.png", CameraView::Pursuit, LightMode::Day, [0.0; 6], false),
        ("service_closeup_day.png", CameraView::Service, LightMode::Day, [0.0; 6], false),
        ("pursuit_dusk.png", CameraView::Pursuit, LightMode::Dusk, [0.0; 6], false),
        ("pursuit_night_wet.png", CameraView::Pursuit, LightMode::Night, [0.75; 6], true),
    ];

    for &(name, cam, light, water, brake_vis) in shots {
        sim.camera = cam;
        sim.pursuit_angle = None;
        sim.light = light;
        sim.water = water;
        sim.showers = if water[0] > 0.0 { [0.55; 6] } else { [0.0; 6] };
        for c in &mut sim.cars {
            c.braking_visual = brake_vis;
        }
        sim.step(0.016, InputState::default(), 1024.0, 680.0);
        let mut scene = Scene::new();
        render_race_canvas(
            &mut sim,
            &mut resources,
            &mut font_cx,
            &mut layout_cx,
            &mut scene,
            Size::new(1024.0, 680.0),
        );
        render_scene_to_png(&mut renderer, &scene, 1024, 680, &out_dir.join(name));
    }

    // Diverse 4-vehicle grid (FR2 SVT Cobra, MC3 Ducati 999R motorcycle, GT4 Skyline R34, GT4 AC Cobra)
    sim.set_car_model(0, "ford-racing-2/cobra");
    sim.set_car_model(1, "midnight-club-3-remix/mc3_vp_ducati_999r_04");
    sim.set_car_model(2, "gran-turismo-4/gt4_niss0021");
    sim.set_car_model(3, "gran-turismo-4/gt4_ac_0014");
    sim.camera = CameraView::Follow;
    sim.light = LightMode::Day;
    sim.water = [0.0; 6];
    sim.showers = [0.0; 6];
    sim.reset_race();
    sim.start_from_grid();
    for _ in 0..45 {
        sim.step(0.04, InputState::default(), 1024.0, 680.0);
    }
    let mut scene = Scene::new();
    render_race_canvas(
        &mut sim,
        &mut resources,
        &mut font_cx,
        &mut layout_cx,
        &mut scene,
        Size::new(1024.0, 680.0),
    );
    render_scene_to_png(
        &mut renderer,
        &scene,
        1024,
        680,
        &out_dir.join("mixed_grid_day.png"),
    );

    // Garage showroom preview + thumbnail strip check
    let cat = car_catalog();
    let preview_spec = cat.by_id("gran-turismo-4/gt4_mazd0013").unwrap_or(&cat.cars[0]);
    let strip_specs: Vec<_> = cat.cars.iter().take(4).collect();
    let mut gscene = Scene::new();
    {
        resources.ensure_fonts(&mut font_cx);
        let mut painter = masonry::imaging::Painter::new(&mut gscene);
        render_garage_preview(
            &mut painter,
            &mut font_cx,
            &mut layout_cx,
            &mut resources.car_sprites,
            preview_spec,
            "YOU",
            Size::new(480.0, 240.0),
        );
        let mut sub_scene = Scene::new();
        {
            let mut sp = masonry::imaging::Painter::new(&mut sub_scene);
            render_garage_thumb_strip(
                &mut sp,
                &mut resources.car_sprites,
                &strip_specs,
                &preview_spec.id,
                cat.thumb_grid,
                cat.thumb_size,
                Size::new(480.0, 72.0),
            );
        }
        render_scene_to_png(&mut renderer, &sub_scene, 480, 72, &out_dir.join("garage_thumbs.png"));
    }
    render_scene_to_png(&mut renderer, &gscene, 480, 240, &out_dir.join("garage_preview.png"));

    // MC3 Open-World 3D-to-2D City Street Circuit Snapshots across all 4 cities!
    let tcat = track_catalog();
    sim.set_car_model(0, "midnight-club-3-remix/mc3_vp_350z_04");
    sim.set_car_model(1, "midnight-club-3-remix/mc3_vp_corvettez06_03");
    sim.set_car_model(2, "gran-turismo-4/gt4_mazd0013");
    sim.set_car_model(3, "midnight-club-los-angeles/mcla_vp_am_vantage_07");

    type CityShot = (&'static str, CityFilter, CameraView, LightMode, [f64; 6], usize);
    let city_shots: &[CityShot] = &[
        ("mc3_san_diego_day.png", CityFilter::SanDiego, CameraView::Follow, LightMode::Day, [0.0; 6], 110),
        ("mc3_san_diego_pursuit.png", CityFilter::SanDiego, CameraView::Pursuit, LightMode::Day, [0.0; 6], 110),
        ("mc3_atlanta_dusk.png", CityFilter::Atlanta, CameraView::Follow, LightMode::Dusk, [0.0; 6], 105),
        ("mc3_detroit_day.png", CityFilter::Detroit, CameraView::Follow, LightMode::Day, [0.0; 6], 105),
        ("mc3_tokyo_night_wet.png", CityFilter::Tokyo, CameraView::Pursuit, LightMode::Night, [0.78; 6], 115),
        ("mc3_tokyo_wide.png", CityFilter::Tokyo, CameraView::Wide, LightMode::Night, [0.45; 6], 115),
    ];

    for &(fname, cf, cam, light, water, steps) in city_shots {
        let idxs = tcat.filter_routes(cf);
        let route_id = tcat.routes[idxs[0]].id.clone();
        sim.set_track(&route_id);
        sim.camera = cam;
        sim.pursuit_angle = None;
        sim.light = light;
        sim.water = water;
        sim.showers = if water[0] > 0.0 { [0.55; 6] } else { [0.0; 6] };
        sim.start_from_grid();
        for _ in 0..steps {
            sim.step(0.04, InputState::default(), 1024.0, 680.0);
        }
        let mut cscene = Scene::new();
        render_race_canvas(
            &mut sim,
            &mut resources,
            &mut font_cx,
            &mut layout_cx,
            &mut cscene,
            Size::new(1024.0, 680.0),
        );
        render_scene_to_png(&mut renderer, &cscene, 1024, 680, &out_dir.join(fname));
    }
}
