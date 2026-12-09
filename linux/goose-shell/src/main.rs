//! Goose Shell: Windows-11-style userspace shell for Linux (option B).
//!
//! Renders into /dev/fb0 when available, reads evdev input, and can also render
//! a headless PPM frame on any host for verification. The Product Sans bitmap
//! atlas and Blue Bliss wallpaper are transferred from Goose OS.

#![allow(dead_code)]

mod app_click;
mod app_common;
mod audio;
mod app_draw;
mod app_fun_draw;
mod app_layout;
mod fb;
mod font;
mod font_generated;
mod input;
mod state;
mod surface;
mod ui;
mod ui_draw;
mod wallpaper;
mod wallpaper_data;
mod widgets;

use fb::{Options, Presenter};
use state::App;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn target_fps() -> f64 {
    // 0 / "unlimited" / "max" = uncapped. Default 0 (unlimited) for max FPS.
    match std::env::var("GOOSE_FPS").ok().as_deref() {
        Some("0") | Some("unlimited") | Some("max") | Some("uncapped") => 0.0,
        Some(v) => v.parse::<f64>().ok().filter(|v| *v >= 1.0 && *v <= 1000.0).unwrap_or(0.0),
        None => 0.0,
    }
}

struct Args {
    w: i32,
    h: i32,
    ppm: Option<PathBuf>,
    framebuffer: bool,
    frames: Option<u64>,
    bench: Option<f64>,
    demo: bool,
    all_apps: bool,
    menu: bool,
    app: Option<String>,
    screen: Option<String>,
    phase_t: Option<f64>,
}

fn usage() {
    println!(
        "goose-shell \u{2014} Windows-11-style shell for Linux\n\
         \n\
         Usage: goose-shell [options]\n\
         \n\
         --width N        surface width  (default: framebuffer or 1920)\n\
         --height N       surface height (default: framebuffer or 1080)\n\
         --ppm PATH       write a headless PPM frame\n\
         --fb             render to /dev/fb0 (default on Linux)\n\
         --no-fb          do not touch /dev/fb0\n\
         --frames N       render N frames then exit\n\
         --bench SECS     render for SECS seconds then report FPS\n\
         --demo           open a few apps with content\n\
         --all-apps       open every catalog app (55)\n\
         --menu           open the start menu\n\
         --app NAME       open one app by title prefix (e.g. --app snake)\n\
         --screen S       boot | lock | desktop | shutdown | restart\n\
         --phase-t SECS   advance the current screen animation\n\
         -h, --help       show this help"
    );
}

fn parse_args() -> Args {
    let mut a = Args {
        w: 0,
        h: 0,
        ppm: None,
        framebuffer: cfg!(target_os = "linux"),
        frames: None,
        bench: None,
        demo: false,
        all_apps: false,
        menu: false,
        app: None,
        screen: None,
        phase_t: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--width" => a.w = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--height" => a.h = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--ppm" => a.ppm = it.next().map(PathBuf::from),
            "--fb" => a.framebuffer = true,
            "--no-fb" => a.framebuffer = false,
            "--frames" => a.frames = it.next().and_then(|v| v.parse().ok()),
            "--bench" => a.bench = it.next().and_then(|v| v.parse().ok()),
            "--demo" => a.demo = true,
            "--all-apps" => a.all_apps = true,
            "--menu" => a.menu = true,
            "--app" => a.app = it.next(),
            "--screen" => a.screen = it.next(),
            "--phase-t" => a.phase_t = it.next().and_then(|v| v.parse().ok()),
            "-h" | "--help" => {
                usage();
                std::process::exit(0);
            }
            other => eprintln!("[goose-shell] ignoring unknown argument: {other}"),
        }
    }
    if a.w == 0 || a.h == 0 {
        if let Some((fw, fh)) = fb::probe_size() {
            if a.w == 0 {
                a.w = fw;
            }
            if a.h == 0 {
                a.h = fh;
            }
        }
    }
    if a.w == 0 {
        a.w = 1920;
    }
    if a.h == 0 {
        a.h = 1080;
    }
    if a.ppm.is_some() && a.frames.is_none() {
        a.frames = Some(2);
    }
    a
}

fn demo(shell: &mut ui::Shell, menu: bool, all_apps: bool) {
    if all_apps {
        for app in crate::state::ALL_APPS {
            shell.open(app);
        }
    } else {
        shell.open(App::Files);
        shell.open(App::Notes);
        shell.open(App::Calculator);
        shell.open(App::Clock);
    }
    if menu {
        shell.start_open = true;
    }
}

fn main() {
    let args = parse_args();
    let target_fps = target_fps();
    let fps_label = if target_fps <= 0.0 { "unlimited".to_string() } else { format!("{:.0}", target_fps) };
    eprintln!(
        "[goose-shell] {}x{} target {} fps",
        args.w, args.h, fps_label
    );
    let opts = Options { ppm: args.ppm.clone(), framebuffer: args.framebuffer };
    let mut presenter = Presenter::open(&opts);
    let mut shell = ui::Shell::new(args.w, args.h);
    shell.set_backend(presenter.backend());
    if args.demo || args.all_apps {
        demo(&mut shell, args.menu, args.all_apps);
        shell.set_phase(ui::Phase::Desktop);
    }
    if let Some(name) = &args.app {
        let lower = name.to_lowercase();
        match state::ALL_APPS
            .iter()
            .find(|a| a.title().to_lowercase().starts_with(&lower))
        {
            Some(app) => {
                shell.set_phase(ui::Phase::Desktop);
                shell.open(*app);
            }
            None => {
                eprintln!("[goose-shell] unknown app '{name}'");
                std::process::exit(2);
            }
        }
    }
    if let Some(s) = &args.screen {
        let p = match s.as_str() {
            "preloader" => ui::Phase::Preloader,
            "boot" => ui::Phase::Boot,
            "lock" => ui::Phase::Lock,
            "desktop" => ui::Phase::Desktop,
            "shutdown" => ui::Phase::Shutdown,
            "restart" => ui::Phase::Restart,
            other => {
                eprintln!("[goose-shell] unknown screen '{other}' (preloader|boot|lock|desktop|shutdown|restart)");
                ui::Phase::Desktop
            }
        };
        shell.set_phase(p);
    }
    if let Some(t) = args.phase_t {
        shell.phase_t = t;
    }
    let rx = input::spawn();

    let mut last = Instant::now();
    let mut last_draw = Instant::now();
    let started = Instant::now();
    let mut frames: u64 = 0;
    loop {
        while let Ok(ev) = rx.try_recv() {
            shell.event(ev);
        }
        shell.flush_pointer();

        // Display picker: render at requested resolution, scale to physical output.
        if let Some((w, h)) = shell.st.requested_resolution.take() {
            let w = w.clamp(320, 7680);
            let h = h.clamp(200, 4320);
            shell.resize(w, h);
            presenter.reprobe();
            let actual_resolution_changed = presenter.change_resolution(w, h);
            presenter.reprobe();
            if actual_resolution_changed {
                presenter.set_render_override(None); // real output resolution changed
            } else {
                presenter.set_render_override(Some((w, h))); // scale rendered output as fallback
            }
            shell.needs_draw = true;
        }
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f64().clamp(0.0, 0.1); // clamp to avoid huge jumps after stalls
        last = now;

        shell.tick(dt); // update every frame
        // Pick up framebuffer resolution changes (resizable VM window).
        // When a render-resolution override is active, don't reset to physical size.
        if frames % 120 == 0 && presenter.render_override().is_none() {
            if let Some((fw, fh)) = fb::probe_size() {
                if fw != shell.size().0 || fh != shell.size().1 {
                    shell.resize(fw, fh);
                    presenter.reprobe();
                    shell.needs_draw = true;
                }
            }
        }
        // When a frame cap is set, also cap full-screen animated phases to avoid
        // burning emulated CPU. Unlimited mode (default) never caps.
        if target_fps > 0.0
            && shell.phase != ui::Phase::Desktop
            && last_draw.elapsed() < Duration::from_secs_f64(1.0 / target_fps)
        {
            shell.needs_draw = false;
        }
        if shell.needs_draw {
            shell.draw();
            presenter.present(&shell.surf, true);
            shell.needs_draw = false;
            shell.present_region = None;
            last_draw = Instant::now();
        } else if let Some(r) = shell.present_region.take() {
            presenter.present_region(&shell.surf, r);
        }
        frames += 1;

        if let Some(limit) = args.frames {
            if frames >= limit {
                break;
            }
        }
        if let Some(secs) = args.bench {
            if started.elapsed().as_secs_f64() >= secs {
                break;
            }
        }
        if shell.quit {
            break;
        }
        if frames % 240 == 0 {
            eprintln!(
                "[goose-shell] {:.0} fps | {} frames | backend {}",
                shell.fps, frames, presenter.backend()
            );
        }
        let elapsed = now.elapsed().as_secs_f64();
        if target_fps > 0.0 {
            let budget = 1.0 / target_fps;
            if elapsed < budget {
                std::thread::sleep(Duration::from_secs_f64(budget - elapsed));
            }
        }
        // target_fps <= 0 means unlimited: no sleep, render as fast as possible.
    }

    let secs = started.elapsed().as_secs_f64().max(1e-6);
    eprintln!(
        "[goose-shell] done: {} frames in {:.2}s = {:.0} fps (backend {})",
        frames,
        secs,
        frames as f64 / secs,
        presenter.backend()
    );
}
