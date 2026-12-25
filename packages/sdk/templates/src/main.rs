mod agent360_src;
mod application;

fn main() -> agent360_sdk::Result<()> {
    application::run()
}
