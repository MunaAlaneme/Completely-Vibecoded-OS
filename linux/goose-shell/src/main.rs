//! Goose Shell: Windows-11-style userspace shell for Linux (option B).
//!
//! Renders into /dev/fb0 when available, reads evdev input, and can also render
//! a headless PPM frame on any host for verification. The Product Sans bitmap
//! atlas and Blue Bliss wallpaper are transferred from Goose OS.

#![allow(dead_code)]

mod app_click;
mod app_common;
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

const TARGET_FPS: f64 = 240.0;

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
         --all-apps       open every catalog app (37)\n\
         --menu           open the start menu\n\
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
    eprintln!(
        "[goose-shell] {}x{} target {:.0} fps",
        args.w, args.h, TARGET_FPS
    );
    let opts = Options { ppm: args.ppm.clone(), framebuffer: args.framebuffer };
    let mut presenter = Presenter::open(&opts);
    let mut shell = ui::Shell::new(args.w, args.h);
    shell.set_backend(presenter.backend());
    if args.demo || args.all_apps {
        demo(&mut shell, args.menu, args.all_apps);
    }
    let rx = input::spawn();

    let mut last = Instant::now();
    let started = Instant::now();
    let mut frames: u64 = 0;
    loop {
        while let Ok(ev) = rx.try_recv() {
            shell.event(ev);
        }
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f64();
        last = now;

        shell.tick(dt);
        shell.draw();
        presenter.present(&shell.surf, true);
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
        let budget = 1.0 / TARGET_FPS;
        if elapsed < budget {
            std::thread::sleep(Duration::from_secs_f64(budget - elapsed));
        }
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
