//! Standalone desktop frontend for the MTK apple/JRA emulator.

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use jraemu_core::virtual_keypad::{self, KeypadHold, Layout};
use jraemu_core::{JraMachine, JraPackage, Resolution};

mod gamepad;
mod input;
use input::RemapSpec;

#[derive(Parser, Debug)]
#[command(name = "jraemu", about = "MTK apple/JRA application emulator")]
struct Args {
    /// A `.jra` package or an installed `apple/<app>` directory
    #[arg(value_name = "PATH")]
    path: PathBuf,

    /// Register an installed directory as a StartApplet target (repeatable)
    #[arg(long, value_name = "DIR")]
    applet: Vec<PathBuf>,

    /// Window scale factor (integer)
    #[arg(long, default_value_t = 1)]
    scale: usize,

    /// Show the on-screen virtual keypad
    #[arg(long)]
    virtual_keypad: bool,

    /// Force a screen resolution WxH (e.g. 240x320)
    #[arg(long, value_name = "WxH")]
    screen: Option<String>,

    /// Print package information and exit
    #[arg(long)]
    info: bool,

    /// Run without opening a window
    #[arg(long)]
    headless: bool,

    /// Frames to run in headless mode
    #[arg(long, default_value_t = 60)]
    frames: u64,

    /// Write a PNG screenshot in headless mode
    #[arg(short = 'S', long)]
    screenshot: Option<PathBuf>,

    /// Remap a guest key in GUEST_KEY:KEY format
    #[arg(long = "remap", value_name = "GUEST_KEY:KEY")]
    remappings: Vec<RemapSpec>,
}

fn parse_resolution(s: &str) -> Option<Resolution> {
    let mut it = s.split(['x', 'X', '×']);
    let w = it.next()?.parse().ok()?;
    let h = it.next()?.parse().ok()?;
    Some(Resolution::new(w, h))
}

fn load_machine(args: &Args) -> Result<JraMachine> {
    let resolution = args
        .screen
        .as_deref()
        .and_then(parse_resolution)
        .unwrap_or_default();
    let mut machine = JraMachine::with_resolution(resolution);
    if args.path.is_dir() {
        machine
            .load_directory(&args.path)
            .with_context(|| format!("loading {}", args.path.display()))?;
    } else {
        let pkg = JraPackage::from_path(&args.path)?;
        machine
            .load_package(&pkg)
            .with_context(|| format!("loading {}", args.path.display()))?;
    }
    for path in &args.applet {
        let mut target = JraMachine::new();
        target
            .load_directory(path)
            .with_context(|| format!("loading applet {}", path.display()))?;
        machine.register_applet(target)?;
    }
    Ok(machine)
}

fn main() -> Result<()> {
    env_logger::init();
    let args = Args::parse();
    let mut machine = load_machine(&args)?;

    println!("JraEmu — {} ({:?})", machine.name, machine.state());

    if args.info {
        if let Some(aif) = &machine.aif {
            println!("{}", aif.summary());
        }
        println!(
            "screen: {}x{}",
            machine.screen.resolution.width, machine.screen.resolution.height
        );
        println!("program (app.eda): {} bytes", machine.program.len());
        println!("block (game.bin): {} bytes", machine.block.len());
        return Ok(());
    }

    machine.boot(jraemu_core::DEFAULT_INSTRUCTION_LIMIT)?;

    if args.headless {
        for _ in 0..args.frames {
            machine.run_frame(jraemu_core::DEFAULT_INSTRUCTION_LIMIT)?;
        }
        if let Some(path) = &args.screenshot {
            anyhow::ensure!(
                machine.presentations() > 0,
                "guest has not presented a frame"
            );
            let pixels = machine.frame_pixels();
            let w = machine.screen.resolution.width as u32;
            let h = machine.screen.resolution.height as u32;
            let mut buf = Vec::with_capacity(pixels.len() * 3);
            for p in &pixels {
                buf.push((p >> 16) as u8);
                buf.push((p >> 8) as u8);
                buf.push(*p as u8);
            }
            image::save_buffer(path, &buf, w, h, image::ExtendedColorType::Rgb8)?;
            println!("screenshot: {}", path.display());
        }
        return Ok(());
    }

    run_window(&args, &mut machine)
}

fn run_window(args: &Args, machine: &mut JraMachine) -> Result<()> {
    use minifb::{Key, MouseButton, MouseMode, Window, WindowOptions};

    let scale = args.scale.max(1);
    let scale_i32 = scale as i32;
    let sw = machine.screen.resolution.width;
    let sh = machine.screen.resolution.height;
    let layout = Layout::new(sw as u32, sh as u32);
    let (canvas_width, canvas_height) = if args.virtual_keypad {
        let (width, height) = layout.canvas_size();
        (width as usize, height as usize)
    } else {
        (sw, sh)
    };
    let w = canvas_width * scale;
    let h = canvas_height * scale;
    let mut window = Window::new(
        &format!("JraEmu — {}", machine.name),
        w,
        h,
        WindowOptions::default(),
    )
    .context("failed to create window")?;
    window.set_target_fps(30);

    let mut buffer = vec![0u32; w * h];
    let mut canvas = Vec::new();
    let mut hold = KeypadHold::new();
    let keyboard = input::KeyboardMapper::new(&args.remappings);
    let mut gamepad = gamepad::GamepadMapper::new();
    while window.is_open() && !window.is_key_down(Key::Escape) {
        let mut states = keyboard.states(|key| window.is_key_down(key));
        gamepad.or_into(&mut states);
        let pressed = window.get_mouse_down(MouseButton::Left);
        let point = window
            .get_mouse_pos(MouseMode::Discard)
            .map(|(x, y)| (x as i32 / scale_i32, y as i32 / scale_i32));
        let dock = if args.virtual_keypad && pressed {
            point.and_then(|(x, y)| {
                layout
                    .in_keypad_area(x, y)
                    .then(|| layout.button_at(x, y).map(|button| button.key))
                    .flatten()
            })
        } else {
            None
        };
        hold.set(dock);
        let touch = if pressed {
            point.and_then(|(x, y)| {
                if args.virtual_keypad && layout.in_keypad_area(x, y) {
                    None
                } else {
                    let (guest_x, guest_y) = if args.virtual_keypad {
                        (layout.guest_x(), layout.guest_y())
                    } else {
                        (0, 0)
                    };
                    let gx = x - guest_x;
                    let gy = y - guest_y;
                    if (0..sw as i32).contains(&gx) && (0..sh as i32).contains(&gy) {
                        Some((gx as u16, gy as u16))
                    } else {
                        None
                    }
                }
            })
        } else {
            None
        };
        machine.input.set_touch(touch);
        if let Some(key) = hold.held() {
            states[key.code() as usize] = true;
        }
        input::apply_states(&mut machine.input, &states);

        // Compose the unscaled canvas, then upscale it by integer factor.
        canvas.clear();
        if args.virtual_keypad {
            canvas.resize(canvas_width * canvas_height, 0);
            let guest_x = layout.guest_x() as usize;
            let guest_y = layout.guest_y() as usize;
            let pixels = machine.frame_pixels();
            for row in 0..sh {
                let src = row * sw;
                let dst = (row + guest_y) * canvas_width + guest_x;
                canvas[dst..dst + sw].copy_from_slice(&pixels[src..src + sw]);
            }
            virtual_keypad::draw(
                &mut canvas,
                canvas_width as u32,
                canvas_height as u32,
                sw as u32,
                sh as u32,
                hold.held(),
            );
        } else {
            canvas.extend_from_slice(&machine.frame_pixels());
        }
        for y in 0..canvas_height {
            for x in 0..canvas_width {
                let px = canvas[y * canvas_width + x];
                for sy in 0..scale {
                    let base = (y * scale + sy) * w + x * scale;
                    buffer[base..base + scale].fill(px);
                }
            }
        }
        window
            .update_with_buffer(&buffer, w, h)
            .context("failed to update window")?;
        machine.run_frame(jraemu_core::DEFAULT_INSTRUCTION_LIMIT)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_virtual_keypad_flag() {
        let args = Args::try_parse_from(["jraemu", "game.jra", "--virtual-keypad"]).unwrap();
        assert!(args.virtual_keypad);
    }

    #[test]
    fn parses_key_remappings() {
        let args = Args::try_parse_from([
            "jraemu",
            "game.jra",
            "--remap",
            "enter:space",
            "--remap",
            "up:w",
        ])
        .unwrap();

        assert_eq!(args.remappings.len(), 2);
        assert_eq!(args.remappings[0].to_string(), "enter:space");
    }

    #[test]
    fn rejects_invalid_key_remappings() {
        assert!(Args::try_parse_from(["jraemu", "game.jra", "--remap", "enter:escape"]).is_err());
    }
}
