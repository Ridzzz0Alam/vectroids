mod app;
mod draw;
mod hud;
mod keys;
mod physics;
mod screens;

fn main() -> std::io::Result<()> {
    app::run()
}
